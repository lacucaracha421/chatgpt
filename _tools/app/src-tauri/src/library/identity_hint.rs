//! Optional, read-only suggestions. The native side owns all source paths.
use super::{
    character_sources::Source,
    character_worker::{RuntimeConfig, Worker},
    characters::{Error, Result},
    Library,
};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hint {
    work: String,
    character: Option<String>,
    agreement: bool,
    name_agreement: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    registered_tag: Option<String>,
    // A hidden or already registered name cannot justify a weak work suggestion.
    #[serde(skip_serializing)]
    work_only_eligible: bool,
}

#[derive(Deserialize)]
struct Reply {
    hint: Option<Hint>,
}

#[derive(PartialEq)]
pub(super) struct Sample {
    pub(super) hash: String,
    pub(super) relative: String,
    pub(super) pixai: BTreeMap<String, BTreeMap<String, f64>>,
}

pub(super) fn sample(c: &Connection, id: &str) -> rusqlite::Result<Option<Sample>> {
    let Some((hash, relative)) = c
        .query_row(
            "SELECT a.content_hash,a.relative_path FROM assets a
         WHERE a.id=?1 AND a.media_kind='image' AND a.status='normal'
         AND a.import_source IS NOT 'favorite_cover'
         AND NOT EXISTS(SELECT 1 FROM asset_classifications ac
           JOIN character_excluded_folders x ON x.id=ac.classification_id WHERE ac.asset_id=a.id)",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
    else {
        return Ok(None);
    };
    let mut pixai = BTreeMap::new();
    for category in ["copyright", "character"] {
        let mut stmt = c.prepare_cached(
            "SELECT t.tag,t.score FROM asset_auto_tags t
             JOIN auto_tag_vocabulary v ON v.tag=t.tag
             WHERE t.asset_id=?1 AND v.category=?2
             AND NOT EXISTS(SELECT 1 FROM asset_auto_tag_edits e
                WHERE e.asset_id=t.asset_id AND e.tag=t.tag AND e.state='removed')
             ORDER BY t.score DESC,t.tag LIMIT 2",
        )?;
        let tags = stmt
            .query_map([id, category], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        pixai.insert(category.to_owned(), tags);
    }
    Ok(Some(Sample {
        hash,
        relative,
        pixai,
    }))
}

fn visible(c: &Connection, ids: &[String], mut hint: Hint) -> rusqlite::Result<Option<Hint>> {
    let removed = |tag: &str| -> rusqlite::Result<bool> {
        for id in ids {
            if c.query_row(
                "SELECT EXISTS(SELECT 1 FROM asset_auto_tag_edits
                WHERE asset_id=?1 AND tag=?2 AND state='removed')",
                [id.as_str(), tag],
                |r| r.get(0),
            )? {
                return Ok(true);
            }
        }
        Ok(false)
    };
    if removed(&hint.work)? {
        return Ok(None);
    }
    if let Some(tag) = hint.character.as_deref() {
        let (ignored, linked): (bool, bool) = c.query_row(
            "SELECT EXISTS(SELECT 1 FROM character_suggestion_ignored_tags WHERE tag=?1),
             EXISTS(SELECT 1 FROM character_target_tagger_tags WHERE tag=?1)",
            [tag],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let hidden = ignored || removed(tag)?;
        if linked && !hidden {
            hint.registered_tag = Some(tag.to_owned());
        }
        if linked || hidden {
            hint.character = None;
            hint.name_agreement = false;
        }
    }
    Ok((hint.character.is_some() || hint.work_only_eligible).then_some(hint))
}

impl Library {
    pub fn identity_hint(&self, mut config: RuntimeConfig, ids: &[String]) -> Result<Option<Hint>> {
        if !(1..=3).contains(&ids.len()) || ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
            return Err(Error::Invalid("서로 다른 이미지 1~3장을 선택해 주세요."));
        }
        let read_samples = || {
            self.read_without_lock(|c| {
                Ok(ids
                    .iter()
                    .map(|id| sample(c, id))
                    .collect::<rusqlite::Result<Option<Vec<_>>>>()?)
            })
        };
        let samples = read_samples()?.ok_or(Error::Invalid("추천할 수 없는 이미지예요."))?;
        let mut sources = Vec::new();
        let mut rows = Vec::new();
        for item in &samples {
            let source = Source::capture(self, &item.relative, &item.hash)?;
            rows.push(json!({"path":source.path(),"pixai":item.pixai}));
            sources.push(source);
        }
        config.script = config.sibling_script("haruka_suggestions.py");
        let mut worker = Worker::start(
            &config,
            &self.root.join(".cache/characters"),
            Default::default(),
        )?;
        worker.send(&json!({"rows":rows}))?;
        let reply: Reply = serde_json::from_value(worker.receive()?)?;
        let Some(hint) = reply.hint else {
            return Ok(None);
        };
        for source in sources {
            source.check_identity(self)?;
        }
        if read_samples()?.as_ref() != Some(&samples) {
            return Err(Error::Stale);
        }
        Ok(self.read_without_lock(|c| Ok(visible(c, ids, hint)?))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::characters::tests::Fixture;

    #[test]
    fn ignored_name_is_not_reintroduced_by_the_optional_worker() {
        let f = Fixture::new();
        let c = f.library.connection().unwrap();
        let id = "asset-0".to_string();
        let item = sample(&c, &id).unwrap().unwrap();
        assert_eq!(item.pixai.len(), 2);
        c.execute(
            "INSERT INTO character_suggestion_ignored_tags(tag,ignored_at) VALUES('ignored','now')",
            [],
        )
        .unwrap();
        let hint = |work_only_eligible| Hint {
            work: "series".into(),
            character: Some("ignored".into()),
            agreement: true,
            name_agreement: true,
            registered_tag: None,
            work_only_eligible,
        };
        assert!(visible(&c, std::slice::from_ref(&id), hint(false))
            .unwrap()
            .is_none());
        let result = visible(&c, &[id], hint(true)).unwrap().unwrap();
        assert_eq!(result.character, None);
        assert!(!result.name_agreement);
    }
}
