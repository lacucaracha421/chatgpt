//! Standalone PC controls. Only explicit actions change library or machine settings.
use super::{series, MemoEditor};
use crate::library::{auto_tag_inbox::FILES, character_worker::RuntimeConfig};
use serde_json::{json, Value};
use std::collections::HashMap;

type Result<T> = std::result::Result<T, &'static str>;
const INBOX: &str = "자동 태그 폴더 설정 확인 필요";
const MODEL: &str = "이 PC의 캐릭터 인식 환경 확인 필요";
const READ: &str = "캐릭터 인식 상태 불러오기 실패";

impl MemoEditor {
    /// Removing a manual tag and removing a prediction need different undo operations.
    pub fn pc_edit_auto_tag(&self, asset: &str, tag: &str, op: &str) -> Result<bool> {
        use crate::library::auto_tags::{AutoTagEdit, AutoTagSource};
        let mut manual = false;
        let edit = match op {
            "add" => AutoTagEdit::Add,
            "remove" => {
                let tags = self
                    .0
                    .asset_auto_tags(asset)
                    .map_err(|_| "자동 태그 조회 실패")?;
                let row = tags
                    .tags
                    .iter()
                    .find(|item| item.tag == tag)
                    .ok_or("태그 변경됨 · 다시 확인 필요")?;
                manual = row.source == AutoTagSource::Added;
                AutoTagEdit::Remove
            }
            "reset" => AutoTagEdit::Reset,
            _ => return Err("지원하지 않는 태그 작업"),
        };
        self.0
            .edit_asset_auto_tag(asset, tag, edit)
            .map_err(|_| "자동 태그 저장 실패")?;
        Ok(manual)
    }

    pub fn automation(&self, op: &str, value: &str) -> Result<Value> {
        if self.0.machine_settings_path().is_none() {
            if let Some(path) = super::machine_settings() {
                self.0.use_machine_settings(path);
            }
        }
        let mut message = String::new();
        match op {
            "read" => {}
            "history" => {
                return self
                    .0
                    .character_incremental_status()
                    .map(|status| json!(status))
                    .map_err(|_| READ)
            }
            "history-pause" => {
                let pause = match value {
                    "pause" => true,
                    "resume" => false,
                    _ => return Err(READ),
                };
                // Keep the same pause group as pause_character_reference_refresh.
                self.0
                    .set_character_reference_refresh_paused(pause)
                    .map_err(|_| "과거 미분류 갱신 설정 저장 실패")?;
                self.0
                    .set_character_incremental_paused(pause)
                    .map_err(|_| "자동 분석 설정 저장 실패")?;
                message = if pause {
                    "캐릭터 분석 및 갱신 일시 정지"
                } else {
                    "캐릭터 분석 및 갱신 재개"
                }
                .into();
            }
            "setup" => {
                if std::env::var_os("LAKOMICS_CHARACTER_PYTHON").is_some()
                    || std::env::var_os("LAKOMICS_CHARACTER_MODELS").is_some()
                {
                    return Err("환경 변수로 지정된 분석 환경 사용 중");
                }
                let [python, models]: [std::path::PathBuf; 2] =
                    serde_json::from_str(value).map_err(|_| MODEL)?;
                if !python.is_absolute()
                    || !python.is_file()
                    || !models.is_absolute()
                    || !models.is_dir()
                {
                    return Err("Python 실행 파일과 모델 폴더 확인 필요");
                }
                let (script, settings) = series::runtime_paths().map_err(|_| MODEL)?;
                RuntimeConfig::setup(python, models, script, &settings).map_err(|e| match e {
                    crate::library::characters::Error::Stale => "설정 변경됨 · 다시 선택 필요",
                    _ => "분석 환경 검증 실패 · Python 및 CCIP·detector 모델 확인 필요",
                })?;
                message = "분석 환경 검증 및 저장 완료".into();
            }
            "progress" => return Ok(json!(self.0.character_shadow_backfill_status())),
            "series" => return self.readiness(value),
            "accuracy" => {
                use crate::library::character_shadow_review::ShadowReviewQuery;
                // Request the same summaries as the PC table only when it opens.
                let counts = |mode| {
                    self.0
                        .character_shadow_review_page(ShadowReviewQuery {
                            offset: 0,
                            limit: 1,
                            mode,
                            series_id: None,
                        })
                        .map(|page| page.summary)
                        .map_err(|_| "판정 기록 불러오기 실패")
                };
                let candidates = counts(None)?;
                let secondary = counts(Some("doubtful".into()))?;
                return Ok(json!([
                    candidates.automatic,
                    candidates.recommended,
                    secondary.doubtful
                ]));
            }
            "clear" => {
                let n = self
                    .0
                    .clear_s36_automatic(value)
                    .map_err(|_| "학습 인식 분류 해제 실패")?;
                return Ok(json!(n));
            }
            "broad" => self
                .0
                .set_character_broad_folder_scope(value == "on")
                .map_err(|_| "넓은 폴더 인식 설정 저장 실패")?,
            "fallback" => {
                let (folder_id, series_id) = value
                    .split_once('|')
                    .ok_or("기본 보관 폴더 설정이 올바르지 않습니다.")?;
                let target = (!series_id.trim().is_empty()).then_some(series_id.trim());
                self.0
                    .set_character_broad_folder_fallback(folder_id, target)
                    .map_err(|_| "기본 보관 폴더 저장 실패")?;
            }
            "enabled" => self
                .0
                .set_character_incremental_paused(value != "on")
                .map_err(|_| "자동 분석 설정 저장 실패")?,
            "scoring" => {
                let (script, settings) = series::runtime_paths().map_err(|_| MODEL)?;
                RuntimeConfig::update_shadow(script, &settings, true).map_err(|_| MODEL)?;
            }
            "backfill" => {
                if !self.start_idle_organizer() {
                    return Err("자동 분석 설정과 인식 환경을 확인하십시오.");
                }
                self.0.character_shadow_backfill_start().map_err(|_| {
                    "기존 이미지 분석 시작 실패. 외형 분석 상태를 확인하십시오."
                })?;
            }
            "cancel" => {
                self.0.character_shadow_backfill_cancel();
            }
            "folder" | "disable" | "apply" => {
                let mut settings = self.0.auto_tag_inbox().map_err(|_| INBOX)?;
                match op {
                    "folder" if !value.is_empty() => settings.folder = Some(value.to_owned()),
                    "disable" => settings.folder = None,
                    "apply" => settings.apply_tagger_review = value == "on",
                    _ => return Err(INBOX),
                }
                self.0
                    .set_auto_tag_inbox(settings.folder, settings.apply_tagger_review)
                    .map_err(|_| INBOX)?;
            }
            "file" => {
                self.0
                    .import_auto_tags(std::path::Path::new(value))
                    .map_err(|_| "가져오기 실패 · 자동 태그 파일 형식과 경로 확인 필요")?;
                message = "자동 태그 파일 가져오기 완료".into();
            }
            "preview" => {
                let preview = self
                    .0
                    .preview_tagger_review()
                    .map_err(|_| "태그 추천 계산 실패")?;
                return Ok(json!(preview));
            }
            "accept" => {
                let applied = self.0.apply_tagger_review(value).map_err(|err| match err {
                    crate::library::characters::Error::Stale => {
                        "추천 대상 변경됨 · 미리보기 다시 실행 필요"
                    }
                    _ => "태그 추천 적용 실패",
                })?;
                message = format!("태그 추천 {}건 적용 완료", applied.recommend.count);
            }
            "import" | "tag" => {
                if self.0.auto_tag_inbox().map_err(|_| INBOX)?.folder.is_none() {
                    return Err(INBOX);
                }
                message = if op == "tag" {
                    let count = crate::auto_jobs::native_auto_tags(&self.0)?;
                    format!("태깅 완료 · 결과 {count}건 가져옴")
                } else {
                    let result = self.0.run_auto_tag_inbox().map_err(|_| INBOX)?;
                    if let Some(reason) = result.skipped {
                        reason
                    } else if result.processed.is_empty() {
                        "가져올 새 결과 없음".into()
                    } else if result.processed.iter().any(|name| {
                        result
                            .settings
                            .last
                            .as_ref()
                            .and_then(|m| m.get(name))
                            .is_none_or(|r| r.error.is_some())
                    }) {
                        "일부 결과 가져오기 실패".into()
                    } else {
                        "새 결과 가져오기 완료".into()
                    }
                };
                self.0.wake_auto_characters();
            }
            _ => return Err(READ),
        }
        let scoring = series::runtime_paths()
            .ok()
            .and_then(|(script, path)| RuntimeConfig::s36_publication(script, &path).ok())
            .map(|s| s.scoring_enabled);
        let inbox = self.0.auto_tag_inbox().ok();
        let last = inbox
            .as_ref()
            .and_then(|i| i.last.as_ref())
            .and_then(|m| m.get(FILES[0]));
        let latest = last.map(|r| {
            if r.error.is_some() {
                return "최근 가져오기 실패".to_string();
            }
            let n = r.imported.get("taggedAssets").copied().unwrap_or_default();
            let date = chrono::DateTime::parse_from_rfc3339(&r.imported_at)
                .ok()
                .map(|t| {
                    t.with_timezone(&chrono::Local)
                        .format("%m.%d %H:%M")
                        .to_string()
                })
                .unwrap_or_default();
            let review = r
                .tagger
                .as_ref()
                .map(|v| format!(" · 확인 요청 {}건", v.recommend))
                .unwrap_or_default();
            format!("{date} · {n}장{review}")
        });
        Ok(json!({
            "status": self.0.character_incremental_status().ok(),
            "scoring": scoring, "runtimeReady": series::runtime().is_ok(),
            "progress": self.0.character_shadow_backfill_status(),
            "inbox": inbox, "latest": latest, "message": message,
            "tagImport": self.0.auto_tag_import_summary().ok().flatten(),
            "broadFallbacks": self.broad_fallbacks()?,
        }))
    }

    fn broad_fallbacks(&self) -> Result<Value> {
        use crate::library::character_scope::{broad_folder_fallback_in, fallback_choices};
        let db = self.0.connection().map_err(|_| READ)?;
        let rows = fallback_choices(&db).map_err(|_| READ)?;
        let mut out = Vec::new();
        for group in rows.chunk_by(|a, b| a.0 == b.0) {
            let (folder_id, folder_name, _, _) = &group[0];
            let current = broad_folder_fallback_in(&db, folder_id).map_err(|_| READ)?;
            let candidates: Vec<_> = group.iter().map(|(_, _, id, name)| (id, name)).collect();
            let current_pos = current
                .as_deref()
                .and_then(|id| candidates.iter().position(|(cid, _)| *cid == id));
            let target_name = current_pos
                .map(|i| format!("{} → 미등록", candidates[i].1))
                .unwrap_or_else(|| "사용 안 함".into());
            let next_id = match current_pos {
                None => candidates[0].0.as_str(),
                Some(i) if i + 1 < candidates.len() => candidates[i + 1].0.as_str(),
                Some(_) => "",
            };
            out.push(json!({
                "folderId": folder_id,
                "folderName": folder_name,
                "targetName": target_name,
                "nextValue": format!("{folder_id}|{next_id}"),
            }));
        }
        Ok(Value::Array(out))
    }

    // Evaluate the selected series only. Cold readiness reads can involve
    // thousands of judgments and must not block opening Settings.
    fn readiness(&self, series: &str) -> Result<Value> {
        if series.is_empty() {
            return self.organizer("series", &Value::Null);
        }
        let counts = self.0.character_s36_readiness(series).map_err(|_| READ)?;
        let db = self.0.connection().map_err(|_| READ)?;
        let mut query = db
            .prepare(
                "SELECT id,display_name FROM character_targets WHERE series_classification_id=?1",
            )
            .map_err(|_| READ)?;
        let names = query
            .query_map([series], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|_| READ)?
            .collect::<rusqlite::Result<HashMap<_, _>>>()
            .map_err(|_| READ)?;
        let undoable = self.0.unreviewed_s36_pairs(series).map_err(|_| READ)?;
        let mut rows = counts
            .into_iter()
            .filter_map(|v| {
                let name = names.get(&v.target_id)?;
                let pending = undoable.get(&v.target_id).map_or(0, Vec::len);
                Some(json!({"name":name,"counts":v,"undoable":pending}))
            })
            .collect::<Vec<_>>();
        rows.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        Ok(Value::Array(rows))
    }
}
