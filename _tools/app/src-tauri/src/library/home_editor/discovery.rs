//! Use the same recognition, snapshot and transaction guards as desktop discovery.
use super::MemoEditor;
use crate::library::character_suggestions;
use crate::library::characters::{Error, Result};
use serde_json::{json, Value};

impl MemoEditor {
    /// Reuse the desktop cache when a writer already exists. A background
    /// shelf read must never acquire a lease ahead of a foreground edit.
    pub fn series_cards(
        editor: Option<&Self>,
        reader: &rusqlite::Connection,
        series: &str,
    ) -> std::result::Result<Vec<(String, usize, usize, Vec<String>)>, &'static str> {
        let rows = match editor {
            Some(editor) => editor.0.character_suggestions(None),
            None => character_suggestions::list_in(reader, character_suggestions::DEFAULT_MINIMUM),
        }
        .map_err(|_| "캐릭터 제안을 불러오지 못했어요.")?;
        Ok(rows
            .into_iter()
            .filter(|v| v.series_id.as_deref() == Some(series))
            .map(|v| (v.tag, v.image_count, v.inside_count, v.sample_asset_ids))
            .collect())
    }

    fn discovery_step(&self, op: &str, data: &Value) -> Result<Value> {
        match op {
            "tags" | "unlink" | "relink" => {
                let id = data["target"].as_str().ok_or(Error::Stale)?;
                if op != "tags" {
                    let tag = data["tag"].as_str().ok_or(Error::Stale)?;
                    if op == "unlink" {
                        self.0.unlink_character_tagger_tag(
                            id,
                            tag,
                            data["pending"].as_u64().ok_or(Error::Stale)?,
                        )?;
                    } else {
                        self.0.relink_character_tagger_tag(id, tag)?;
                    }
                }
                Ok(serde_json::to_value(self.0.character_tagger_tags(id)?)?)
            }
            "inbox" => {
                let mut result = serde_json::to_value(self.0.discovery_inbox()?)?;
                result["folders"] = serde_json::to_value(self.0.all_character_groups()?)?;
                result["ignored"] = json!(self
                    .0
                    .ignored_character_suggestions()?
                    .into_iter()
                    .map(|s| s.tag)
                    .collect::<Vec<_>>());
                Ok(result)
            }
            "scan" => {
                let config = super::series::runtime()?;
                let scan = self
                    .0
                    .discover_characters(config.clone(), true)
                    .or_else(|error| match error {
                        Error::Invalid(_) => Err(error),
                        _ => self.0.discover_characters(config, false),
                    })?;
                Ok(serde_json::to_value(scan)?)
            }
            "hint" => {
                let ids: Vec<String> = serde_json::from_value(data.clone())?;
                Ok(serde_json::to_value(
                    self.0.identity_hint(super::series::runtime()?, &ids)?,
                )?)
            }
            "register" => {
                let request = serde_json::from_value(data.clone())?;
                let target = self.0.register_discovery(request)?;
                Ok(json!({"id":target.id, "revision":target.revision, "name":target.display_name}))
            }
            _ => Err(Error::Stale),
        }
    }

    pub fn discovery(&self, op: &str, data: &Value) -> std::result::Result<Value, &'static str> {
        if matches!(op, "ignore" | "restore") {
            return self.organizer(op, data);
        }
        self.discovery_step(op, data).map_err(|err| match err {
            Error::Invalid(s) => s,
            Error::Stale | Error::NotFound => "목록이 바뀌었어요. 다시 찾아 주세요.",
            _ if op == "hint" => "추천을 불러오지 못했어요.",
            _ if op == "scan" => "외형 비교를 마치지 못했어요. 태그 제안만 보여요.",
            _ => "캐릭터 제안을 처리하지 못했어요. 다시 시도해 주세요.",
        })
    }
}
