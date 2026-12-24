//! Use the same recognition, snapshot and transaction guards as desktop discovery.
use super::MemoEditor;
use crate::library::characters::{Error, Result};
use serde_json::{json, Value};

impl MemoEditor {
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
                if let Some(id) = data.as_str().filter(|id| !id.is_empty()) {
                    return self
                        .0
                        .discover_series(config.clone(), id, true, Default::default())
                        .or_else(|error| match error {
                            Error::Invalid(_) => Err(error),
                            _ => self
                                .0
                                .discover_series(config, id, false, Default::default()),
                        });
                }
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
            Error::Stale | Error::NotFound => "목록이 변경됐습니다. 다시 검색하십시오.",
            _ if op == "hint" => "추천 불러오기 실패",
            _ if op == "scan" => "외형 비교 실패 · 태그 제안만 표시",
            _ => "캐릭터 제안 처리 실패 · 다시 시도하십시오.",
        })
    }
}
