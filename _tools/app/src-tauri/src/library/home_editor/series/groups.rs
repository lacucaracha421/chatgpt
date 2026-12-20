//! Single-character moves keep membership and shelf order in one transaction.
use super::{Error, GroupDraft, Library, Result};
use crate::library::character_groups::{groups_in, save_character_group_in};
use rusqlite::{params, TransactionBehavior};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Undo {
    series: String,
    group: String,
    target: String,
    joined: bool,
    revision: i64,
    old_position: i64,
    position: i64,
}

pub(super) fn transfer(
    lib: &Library,
    series: &str,
    op: &str,
    id: &str,
    value: &str,
) -> Result<String> {
    let undo = (op == "group-undo")
        .then(|| serde_json::from_str::<Undo>(value))
        .transpose()?;
    let (group_id, target, join) = match &undo {
        Some(prior) if prior.series == series => {
            (prior.group.as_str(), prior.target.as_str(), !prior.joined)
        }
        Some(_) => return Err(Error::Stale),
        None => (value, id, op == "group-add"),
    };
    let mut db = lib.connection()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut group = groups_in(&tx, Some(series))?
        .into_iter()
        .find(|g| g.id == group_id)
        .ok_or(Error::Stale)?;
    if group.target_ids.iter().any(|item| item == target) == join {
        return Err(Error::Stale);
    }
    let old_position: i64 = tx.query_row(
        "SELECT o.position FROM character_targets t
         JOIN character_folder_order o ON o.target_id=t.id
         WHERE t.series_classification_id=?1 AND t.id=?2 AND t.role='character'",
        params![series, target],
        |row| row.get(0),
    )?;
    let position = if let Some(prior) = &undo {
        if group.revision != prior.revision || old_position != prior.position {
            return Err(Error::Stale);
        }
        prior.old_position
    } else {
        // Move just this card to the end, keeping all sibling positions unchanged.
        tx.query_row(
            "SELECT coalesce(max(position),0)+1 FROM character_folder_order",
            [],
            |r| r.get(0),
        )?
    };
    if join {
        group.target_ids.push(target.into());
    } else {
        group.target_ids.retain(|item| item != target);
    }
    save_character_group_in(
        &tx,
        GroupDraft {
            id: Some(group.id),
            series_id: series.into(),
            expected_revision: Some(group.revision),
            name: group.name,
            target_ids: group.target_ids,
            delete: false,
        },
    )?;
    tx.execute(
        "UPDATE character_folder_order SET position=?2 WHERE target_id=?1",
        params![target, position],
    )?;
    let result = if undo.is_some() {
        "그룹 변경 취소 완료".to_owned()
    } else {
        let revision = tx.query_row(
            "SELECT revision FROM character_groups WHERE id=?1",
            [group_id],
            |r| r.get(0),
        )?;
        serde_json::to_string(&Undo {
            series: series.into(),
            group: group_id.into(),
            target: target.into(),
            joined: join,
            revision,
            old_position,
            position,
        })?
    };
    tx.commit()?;
    lib.publication_inputs.signal(&[1]);
    Ok(result)
}
