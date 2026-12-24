//! Reuse the PC decision, suggestion and incremental recognition owners.
use super::MemoEditor;
use crate::library::{
    character_suggestions::{MergeSuggestion, RegisterSuggestion},
    characters::{DecisionKind, DecisionRequest, Error, Result},
};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

impl MemoEditor {
    #[cfg(test)]
    pub fn series_confirm_count(&self, series: &str) -> Option<u32> {
        if let Ok(counts) = self.0.character_confirm_counts(Some(series)) {
            return Some(counts.recognition + counts.tag + counts.recheck);
        }
        let (rows, warning) = self.confirmation_snapshot(series).ok()?;
        let count = rows.iter().filter(|r| r["rank"] != 3).count() as u32;
        (count > 0 || warning.is_empty()).then_some(count)
    }

    pub fn confirmation_marker(&self) -> Option<String> {
        self.0.review_marker().ok()
    }

    pub fn confirmation_snapshot(
        &self,
        series: &str,
    ) -> std::result::Result<(Vec<Value>, String), &'static str> {
        let mut failed = Vec::new();
        let rows = self
            .confirmations(series, false, &mut failed)
            .map_err(|_| "확인 목록 불러오기 실패 · 새로고침 필요")?;
        let warning = if failed.is_empty() {
            String::new()
        } else {
            format!("{} 불러오기 실패 · 새로고침 필요", failed.join(" · "))
        };
        Ok((rows, warning))
    }

    // Same priority as the PC ConfirmList. An asset can occur for several
    // characters, but only once per character across all three sources.
    fn confirmations(
        &self,
        series: &str,
        verification: bool,
        failed: &mut Vec<&'static str>,
    ) -> Result<Vec<Value>> {
        use crate::library::character_shadow_review::LocalHint;
        let scope = (!series.is_empty()).then_some(series);
        let (mut members, tags, doubtful) = if verification {
            let mut rows = self.0.verification_items(scope)?.items;
            rows.retain(|r| {
                matches!(
                    r.local_hint.as_ref(),
                    Some(
                        LocalHint::Personal
                            | LocalHint::PerPerson
                            | LocalHint::BothChecks
                            | LocalHint::HeadAgreement
                    )
                )
            });
            (rows, Vec::new(), Vec::new())
        } else {
            fn source<T>(
                result: Result<Vec<T>>,
                name: &'static str,
                failed: &mut Vec<&'static str>,
            ) -> Vec<T> {
                result.unwrap_or_else(|_| {
                    failed.push(name);
                    Vec::new()
                })
            }
            let mut members = source(self.0.member_recommendations(), "캐릭터 추천", failed);
            let known = members
                .iter()
                .map(|v| (v.asset_id.clone(), v.target_id.clone()))
                .collect::<HashSet<_>>();
            match self.0.shadow_review_list(false, scope) {
                Ok(list) => members.extend(
                    list.items
                        .iter()
                        .filter(|v| !known.contains(&(v.asset_id.clone(), v.target_id.clone())))
                        .cloned(),
                ),
                Err(_) => failed.push("외형 인식"),
            }
            let tags = source(self.0.tagger_review_items(), "자동 태그", failed);
            let doubtful = source(
                self.0
                    .shadow_review_list(true, scope)
                    .map(|list| list.items.clone()),
                "재확인",
                failed,
            );
            (members, tags, doubtful)
        };
        // Checking references touches disk. Only assemble characters that
        // actually occur in this review, without reading all folder counts.
        let needed = members
            .iter()
            .chain(&doubtful)
            .map(|r| &r.target_id)
            .chain(tags.iter().map(|r| &r.target_id))
            .collect::<HashSet<_>>();
        let mut ids = Vec::new();
        let mut series_names = HashMap::new();
        {
            let db = self.0.connection()?;
            let mut query = db.prepare(
                "SELECT t.id,c.id,c.name FROM character_targets t
                JOIN character_folder_order o ON o.target_id=t.id
                LEFT JOIN classification_entries c ON c.id=t.series_classification_id
                WHERE ?1 IS NULL OR t.series_classification_id=?1",
            )?;
            let mut data = query.query([scope])?;
            while let Some(row) = data.next()? {
                let id = row.get::<_, String>(0)?;
                if needed.contains(&id) {
                    ids.push(id);
                    if let Some(key) = row.get::<_, Option<String>>(1)? {
                        series_names.insert(key, row.get::<_, String>(2)?);
                    }
                }
            }
        }
        let targets = self
            .0
            .character_targets_unlocked(&ids)?
            .into_iter()
            .map(|t| (t.id.clone(), t))
            .collect::<HashMap<_, _>>();
        let mut rows = Vec::new();
        let mut index = HashMap::new();
        let mut add = |asset: String,
                       target: String,
                       fingerprint: String,
                       rank: u8,
                       crop: Option<[f64; 4]>,
                       tags: bool,
                       refs: Vec<String>| {
            let Some(t) = targets.get(&target) else {
                return;
            };
            if rank == 3 && index.contains_key(&(target.clone(), asset.clone())) {
                return;
            }
            let i=*index.entry((target.clone(),asset.clone())).or_insert_with(||{
                let i=rows.len();
                rows.push(json!({"id":asset,"target":target,"name":t.display_name,"series":t.series_classification_id,
                    "cover":t.thumbnail_asset_id,"seriesName":t.series_classification_id.as_ref().and_then(|id|series_names.get(id)),
                    "fingerprint":fingerprint,"rank":rank,"tags":tags,"crop":crop,
                    "refs":t.references.iter().filter(|r|r.status=="ready").filter_map(|r|r.asset_id.as_ref()).take(4).collect::<Vec<_>>() }));
                i
            });
            let row = &mut rows[i];
            if !refs.is_empty() {
                row["refs"] = json!(refs.into_iter().take(4).collect::<Vec<_>>());
            }
            if crop.is_some() {
                row["crop"] = json!(crop);
            }
            if tags {
                row["tags"] = true.into();
            }
            if rank == 2 {
                row["rank"] = 2.into();
            }
        };
        let folded = if verification {
            Vec::new()
        } else {
            members.extract_if(.., |r| r.folded).collect::<Vec<_>>()
        };
        for r in members {
            add(
                r.asset_id,
                r.target_id,
                r.target_fingerprint,
                0,
                r.verification_box,
                false,
                r.reference_asset_ids,
            );
        }
        for r in tags {
            add(
                r.asset.id,
                r.target_id,
                r.target_fingerprint,
                if r.evidence.reason == "veto" { 2 } else { 1 },
                r.crop.map(|c| c.r#box),
                true,
                vec![],
            );
        }
        for r in doubtful {
            add(
                r.asset_id,
                r.target_id,
                r.target_fingerprint,
                2,
                r.verification_box,
                false,
                r.reference_asset_ids,
            );
        }
        for r in folded {
            add(
                r.asset_id,
                r.target_id,
                r.target_fingerprint,
                3,
                r.verification_box,
                false,
                r.reference_asset_ids,
            );
        }
        rows.sort_by_key(|v| v["rank"].as_i64());
        Ok(rows)
    }

    fn outside(&self, row: &Value) -> Result<bool> {
        if row["tags"] != true {
            return Ok(false);
        }
        let db = self.0.connection()?;
        Ok(db.query_row("WITH RECURSIVE scope(id) AS (SELECT ?1 UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id)
        SELECT NOT EXISTS(SELECT 1 FROM asset_classifications a JOIN scope s ON s.id=a.classification_id WHERE a.asset_id=?2)",
        [text(row,"series"),text(row,"id")],|r|r.get(0))?)
    }
    fn judgment(&self, op: &str, row: &Value) -> Result<Value> {
        let target_id = text(row, "target").to_owned();
        let expected_fingerprint = text(row, "fingerprint").to_owned();
        let asset_ids = vec![text(row, "id").to_owned()];
        let decision = match op {
            "accepted" => DecisionKind::Accepted,
            "accepted_wrong_region" if row["crop"].is_array() => DecisionKind::AcceptedWrongRegion,
            "rejected" => DecisionKind::Rejected,
            "classification_excluded" => DecisionKind::ClassificationExcluded,
            "undo" => DecisionKind::Cleared,
            _ => return Err(Error::Stale),
        };
        if matches!(op, "accepted" | "accepted_wrong_region") && self.outside(row)? {
            if row["outside"] != true {
                return Err(Error::Stale);
            }
            self.0.move_tagger_review_assets_to_character(
                target_id,
                expected_fingerprint,
                asset_ids,
                op == "accepted",
            )?;
            return Ok(Value::Null);
        }
        // History may revisit an older image. Check its own latest judgment
        // and append the clearing decision in the same transaction.
        let mut connection = self.0.connection()?;
        let tx = connection.transaction()?;
        let latest = || -> Result<Value> {
            let sequence: Option<i64> = tx.query_row(
                "SELECT MAX(sequence) FROM character_decisions
                 WHERE target_id=?1 AND source_asset_id=?2",
                [&target_id, &asset_ids[0]],
                |r| r.get(0),
            )?;
            Ok(json!(sequence))
        };
        if op == "undo" && (row["sequence"].is_null() || row["sequence"] != latest()?) {
            return Err(Error::Stale);
        }
        let changed = self.0.write_character_decisions(
            &tx,
            DecisionRequest {
                target_id: target_id.clone(),
                expected_fingerprint,
                asset_ids: asset_ids.clone(),
                decision,
                baseline_fingerprint: None,
                scan_id: None,
            },
        )?;
        let sequence = if changed > 0 { latest()? } else { Value::Null };
        tx.commit()?;
        Ok(sequence)
    }

    fn organize(&self, op: &str, data: &Value) -> Result<Value> {
        let series = text(data, "series");
        let tag = text(data, "tag");
        match op {
            "confirm" | "verification" => {
                let mut failed = Vec::new();
                let rows = self.confirmations(series, op == "verification", &mut failed)?;
                if !failed.is_empty() {
                    return Err(Error::Invalid(
                        "확인 목록 일부 불러오기 실패 · 새로고침 필요",
                    ));
                }
                Ok(Value::Array(rows))
            }
            "outside" => Ok(self.outside(data)?.into()),
            "series" => {
                let scope = self
                    .0
                    .character_series()?
                    .into_iter()
                    .map(|v| v.classification_id)
                    .collect::<HashSet<_>>();
                let mut rows = self
                    .0
                    .list_classifications()?
                    .into_iter()
                    .filter(|v| scope.contains(&v.id) && !v.is_container)
                    .map(|v| json!({"id":v.id,"name":v.name}))
                    .collect::<Vec<_>>();
                rows.sort_by(|a, b| text(a, "name").cmp(text(b, "name")));
                Ok(Value::Array(rows))
            }
            "suggest" => {
                let suggestions=self.0.character_suggestions(None)?.into_iter()
                    .filter(|v|series.is_empty()||v.series_id.as_deref()==Some(series))
                    .map(|v|json!({
                        "id":v.tag,
                        "name":v.tag,
                        "series":v.series_id,
                        "seriesName":v.series_name,
                        "count":v.image_count,
                        "insideCount":v.inside_count,
                        "samples":v.sample_asset_ids,
                        "detail":format!("{}장   {}",v.image_count,v.series_name.unwrap_or_default())
                    }));
                Ok(Value::Array(suggestions.collect()))
            }
            "ignored" => Ok(Value::Array(
                self.0
                    .ignored_character_suggestions()?
                    .into_iter()
                    .map(|v| json!({"id":v.tag,"name":v.tag}))
                    .collect(),
            )),
            "ignore" | "restore" => {
                self.0
                    .set_character_suggestion_ignored(tag, op == "ignore")?;
                Ok(Value::Null)
            }
            "preview" => {
                let detail = self.0.character_suggestion_detail(tag, Some(series))?;
                let targets = self
                    .0
                    .list_character_targets()?
                    .into_iter()
                    .filter(|t| {
                        t.series_classification_id.as_deref() == Some(series)
                            && t.role == "character"
                    })
                    .map(|t| json!({"id":t.id,"name":t.display_name,"fingerprint":t.fingerprint}))
                    .collect::<Vec<_>>();
                Ok(
                    json!({"series":series,"tag":tag,"previewToken":detail.preview_token,"images":detail.images,"refs":detail.reference_ids,"targets":targets}),
                )
            }
            "scope" | "register" => {
                let req: RegisterSuggestion = serde_json::from_value(data.clone())?;
                use crate::library::character_containers::{
                    RegistrationMode, RegistrationPreviewRequest,
                };
                let preview =
                    self.0
                        .character_registration_preview(RegistrationPreviewRequest {
                            series_id: req.series_id.clone(),
                            mode: RegistrationMode::Suggestion,
                            reference_ids: req.reference_ids.clone(),
                        })?;
                let mut scope = serde_json::to_value(&preview)?;
                scope["nestedCount"] = json!(preview.nested_count);
                if op == "scope" {
                    return Ok(scope);
                }
                if preview.image_count > 0
                    && (preview.image_count >= 1000 || preview.other_series)
                    && data["confirmedScope"] != scope
                {
                    return Err(Error::Stale);
                }
                let result = self
                    .0
                    .register_character_suggestion_scoped(req, data["includeNested"] == true)?;
                Ok(json!(result.queued_count))
            }
            "merge" => {
                let req: MergeSuggestion = serde_json::from_value(data.clone())?;
                let result = self.0.merge_character_suggestion(req)?;
                Ok(json!(result.queued_count))
            }
            "status" | "start" | "pause" | "resume" => {
                if op == "pause" {
                    self.0.set_character_incremental_paused(true)?;
                }
                if matches!(op, "start" | "resume") {
                    let config = super::series::runtime()
                        .map_err(|_| Error::Invalid("이 PC의 캐릭터 분석 환경 확인 필요"))?;
                    if op == "resume" {
                        self.0.set_character_incremental_paused(false)?;
                    }
                    self.0.start_character_incremental(config);
                    self.0.wake_character_incremental();
                }
                Ok(serde_json::to_value(
                    self.0.character_incremental_status()?,
                )?)
            }
            _ => self.judgment(op, data),
        }
    }
    pub fn organizer(&self, op: &str, data: &Value) -> std::result::Result<Value, &'static str> {
        self.organize(op, data).map_err(|e| match e {
            Error::Stale | Error::NotFound => "목록이 변경됐습니다. 새로고침 후 다시 시도하십시오.",
            Error::Invalid(s) => s,
            _ => "캐릭터 정리 실패 · 다시 시도하십시오.",
        })
    }
    /// Start the existing queue owner without enabling a paused library or
    /// supplying defaults for missing model settings.
    pub fn start_idle_organizer(&self) -> bool {
        if crate::workload::is_restricted() {
            return false;
        }
        let enabled = self.0.connection().ok().and_then(|db| {
            db.query_row(
                "SELECT NOT paused AND EXISTS(SELECT 1 FROM character_series)
             FROM character_autotag_control WHERE singleton=1",
                [],
                |row| row.get::<_, bool>(0),
            )
            .ok()
        });
        if enabled != Some(true) {
            return false;
        }
        let Ok(config) = super::series::runtime() else {
            return false;
        };
        self.0.character_wake.auto_file.store(true, std::sync::atomic::Ordering::Release);
        self.0.start_character_incremental(config);
        self.0.wake_character_incremental();
        true
    }

    pub fn pending_character_images(&self) -> usize {
        self.0.character_wake.pending_images.load(std::sync::atomic::Ordering::Acquire)
    }

    pub fn suspend_organizer(&self, suspended: bool) {
        self.0
            .character_wake
            .suspend(suspended && !crate::auto_jobs::manual_active(&self.0, "characters"));
    }

    pub fn stop_organizer(&self) {
        self.0.stop_character_incremental();
    }
}
