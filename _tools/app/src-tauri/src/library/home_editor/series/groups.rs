//! Group edits change membership without moving assets between folders.
use super::{Error, GroupDraft, Library, Result};
use crate::library::character_groups::{groups_in, save_character_group_in};
use rusqlite::{params, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Transfer {
    from: String,
    to: String,
    targets: Vec<String>,
    #[serde(default)]
    revisions: Vec<(String, i64)>,
}

/// A whole selection moves together. Empty group IDs denote ungrouped characters.
/// The inverse uses post-commit revisions so undo cannot overwrite newer edits.
pub(super) fn transfer_batch(lib: &Library, series: &str, value: &str) -> Result<String> {
    let mut request: Transfer = serde_json::from_str(value)?;
    let selected: HashSet<_> = request.targets.iter().collect();
    if selected.is_empty() || selected.len() != request.targets.len() || request.from == request.to
    {
        return Err(Error::Stale);
    }
    let mut db = lib.connection()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut groups = groups_in(&tx, Some(series))?;
    for (id, revision) in &request.revisions {
        if !groups
            .iter()
            .any(|g| g.id == *id && g.revision == *revision)
        {
            return Err(Error::Stale);
        }
    }
    for (id, joining) in [(&request.from, false), (&request.to, true)] {
        if id.is_empty() {
            continue;
        }
        let group = groups
            .iter_mut()
            .find(|g| &g.id == id)
            .ok_or(Error::Stale)?;
        if joining {
            // save_character_group_in validates the series, role and absence
            // of a conflicting membership, including ungrouped sources.
            if group
                .target_ids
                .iter()
                .any(|target| selected.contains(target))
            {
                return Err(Error::Stale);
            }
            group.target_ids.extend(request.targets.iter().cloned());
        } else {
            let before = group.target_ids.len();
            group.target_ids.retain(|target| !selected.contains(target));
            if before - group.target_ids.len() != selected.len() {
                return Err(Error::Stale);
            }
        }
        save_character_group_in(
            &tx,
            GroupDraft {
                id: Some(group.id.clone()),
                series_id: series.into(),
                expected_revision: Some(group.revision),
                name: group.name.clone(),
                target_ids: std::mem::take(&mut group.target_ids),
                delete: false,
            },
        )?;
    }
    request.revisions = groups_in(&tx, Some(series))?
        .into_iter()
        .filter(|g| g.id == request.from || g.id == request.to)
        .map(|g| (g.id, g.revision))
        .collect();
    std::mem::swap(&mut request.from, &mut request.to);
    let inverse = serde_json::to_string(&request)?;
    tx.commit()?;
    lib.publication_inputs.signal(&[1]);
    Ok(inverse)
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{characters::tests::Fixture, home_editor::MemoEditor};

    #[test]
    fn batch_group_transfer_preserves_extras_and_is_reversible() {
        let f = Fixture::new();
        let editor = MemoEditor(f.library.clone());
        let series = &f.series;
        editor.edit_series("register", series, "", "").unwrap();
        let a = f
            .library
            .create_character_extras_group(series, "A")
            .unwrap();
        let b = f
            .library
            .create_character_extras_group(series, "B")
            .unwrap();
        for name in ["First", "Second", "Third"] {
            editor
                .edit_series("create", series, &a.group.id, name)
                .unwrap();
        }
        let groups = || f.library.character_groups(series).unwrap();
        let members = |id: &str| {
            groups()
                .into_iter()
                .find(|g| g.id == id)
                .unwrap()
                .target_ids
        };
        let original = members(&a.group.id);
        let run = |value: &str| editor.edit_series("group-transfer", series, "", value);
        let mut request = Transfer {
            from: a.group.id.clone(),
            to: b.group.id.clone(),
            targets: original[..2].to_vec(),
            revisions: Vec::new(),
        };
        let undo = run(&serde_json::to_string(&request).unwrap()).unwrap();
        assert_eq!(members(&a.group.id), original[2..]);
        assert_eq!(members(&b.group.id), original[..2]);
        run(&undo).unwrap();
        assert_eq!(members(&a.group.id), original);
        request.to = "deleted".into();
        assert!(run(&serde_json::to_string(&request).unwrap()).is_err());
        assert_eq!(members(&a.group.id), original);
        assert!(groups().iter().all(|g| g.extras_target_id.is_some()));
    }
}
