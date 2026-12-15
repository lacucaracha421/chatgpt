use super::super::{ledger, model, Draft, Item, Library, Note, State};
use super::{CHECKLIST, DAY_TITLE, QUICK_TITLE, TEXT};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zeroize::Zeroizing;

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum MemoError {
    #[error("다른 기기에서 메모가 변경됐습니다.")]
    Changed,
    #[error("메모를 저장할 수 없습니다.")]
    Unavailable,
    #[error("메모가 너무 깁니다.")]
    TooLong,
}

/// The account worker serializes saves with sync. Compare only this field
/// against the last displayed value so edits to other dates survive a pull.
/// Empty date selects the quick memo. Never obtain a new key or open a library.
pub fn save_memo(lib: &Library, date: &str, expected: &str, value: &str) -> Result<(), MemoError> {
    let key = Zeroizing::new(lib.notes_key().map_err(|_| MemoError::Unavailable)?);
    save_with_key(lib, &key, date, expected, value)
}

fn save_with_key(
    lib: &Library,
    key: &[u8],
    date: &str,
    expected: &str,
    value: &str,
) -> Result<(), MemoError> {
    let state = lib
        .notes_state_with_key(key)
        .map_err(|_| MemoError::Unavailable)?;
    let draft = if date.is_empty() {
        quick(&state, expected, value)?
    } else {
        day(&state, date, expected, value)?
    };
    let Some(draft) = draft else { return Ok(()) };
    let saved = lib
        .notes_save_with_key(key, draft)
        .map_err(|_| MemoError::Unavailable)?;
    if saved.copied_to.is_some() || saved.conflict || saved.read_only {
        return Err(MemoError::Changed);
    }
    Ok(())
}

fn check(note: &Note) -> Result<(), MemoError> {
    if note.content.concealed || note.content.deleted || note.redacted || note.read_only {
        return Err(MemoError::Unavailable);
    }
    if note.conflict || note.conflict_copy {
        return Err(MemoError::Changed);
    }
    Ok(())
}

fn quick(state: &State, expected: &str, value: &str) -> Result<Option<Draft>, MemoError> {
    if value.len() > model::MAX_BODY_BYTES {
        return Err(MemoError::TooLong);
    }
    // The WebView's device-local ID is unavailable here. Use its title fallback.
    let mut matches = state.notes.iter().filter(|n| {
        !n.content.deleted && n.content.kind() == TEXT && n.content.title.trim() == QUICK_TITLE
    });
    let existing = matches
        .clone()
        .filter(|n| !n.content.concealed && !n.read_only)
        .min_by_key(|n| (&n.content.created_at, &n.id));
    if let Some(note) = existing {
        check(note)?;
    } else if state.unreadable > 0 || matches.next().is_some() {
        return Err(MemoError::Unavailable);
    }
    let current = existing.map_or("", |n| n.content.body.as_str());
    if current != expected {
        return Err(MemoError::Changed);
    }
    Ok((current != value).then(|| Draft {
        id: existing.map_or_else(|| Uuid::new_v4().to_string(), |n| n.id.clone()),
        expected_revision: existing.map_or(0, |n| n.local_revision),
        title: existing.is_none().then(|| QUICK_TITLE.into()),
        body: Some(value.into()),
        ..Draft::default()
    }))
}

// Same deterministic UUID as src/notes/dayMemo.ts on all clients.
fn month_id(month: &str) -> String {
    let hash = Sha256::digest(format!("lakomics-day-memo:1:{month}"));
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&hash[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes).to_string()
}

fn day(state: &State, date: &str, expected: &str, value: &str) -> Result<Option<Draft>, MemoError> {
    if !ledger::valid_date(date) {
        return Err(MemoError::Unavailable);
    }
    if value.encode_utf16().count() > 500 {
        return Err(MemoError::TooLong);
    }
    let month = &date[..7];
    let id = month_id(month);
    let title = format!("{DAY_TITLE}{month}");
    let canonical = state.notes.iter().find(|n| n.id == id);
    if let Some(note) = canonical {
        check(note)?;
        if note.content.kind() != CHECKLIST || note.content.title != title {
            return Err(MemoError::Unavailable);
        }
    }
    let mut copies: Vec<_> = state
        .notes
        .iter()
        .filter(|n| !n.content.deleted && n.content.kind() == CHECKLIST && n.content.title == title)
        .collect();
    copies.sort_by_key(|n| (&n.content.updated_at, &n.id));
    let existing = canonical.or_else(|| copies.last().copied());
    if let Some(note) = existing {
        check(note)?;
    } else if state.unreadable > 0 {
        return Err(MemoError::Unavailable);
    }

    // A newer keep-both copy may supply just this date. An empty item masks
    // an older value even when it belongs to a different copy.
    let latest = |key: &str| {
        copies.iter().rev().find_map(|n| {
            n.content
                .items
                .iter()
                .flatten()
                .find(|i| i.id == key)
                .map(|i| (*n, i))
        })
    };
    let mut current = "";
    if let Some((note, item)) = latest(date) {
        check(note)?;
        if !item.text.trim().is_empty() {
            current = &item.text;
        }
    }
    if current != expected {
        return Err(MemoError::Changed);
    }
    let value = if value.trim().is_empty() { "" } else { value };
    if current == value {
        return Ok(None);
    }
    let mut items = existing
        .and_then(|n| n.content.items.clone())
        .unwrap_or_default();
    items.retain(|i| i.id != date);
    // Saving updates the timestamp for the whole month. Never let an older
    // value in this copy supersede another day's more recent edit or deletion.
    if copies.len() > 1 {
        for item in &items {
            if let Some((owner, newest)) = latest(&item.id) {
                if newest.text != item.text {
                    return Err(MemoError::Changed);
                }
                check(owner)?;
            }
        }
    }
    items.push(Item {
        id: date.into(),
        text: value.into(),
        checked: false,
        order: "V".into(),
        extra: Default::default(),
    });
    Ok(Some(Draft {
        id: existing.map_or(id, |n| n.id.clone()),
        expected_revision: existing.map_or(0, |n| n.local_revision),
        kind: existing.is_none().then(|| CHECKLIST.into()),
        title: existing.is_none().then_some(title),
        archived: existing.is_none().then_some(true),
        items: Some(items),
        ..Draft::default()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_memo_edits_keep_other_dates_and_reject_stale_quick_text() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(dir.path()).unwrap();
        let key = [19; 32];
        let save = |date, old, new| save_with_key(&lib, &key, date, old, new);
        save("", "", "초안").unwrap();
        save("", "초안", "변경").unwrap();
        assert_eq!(save("", "초안", "이전"), Err(MemoError::Changed));
        save("2026-10-01", "", "일정").unwrap();
        save("2026-10-02", "", "기록").unwrap();
        save("2026-10-01", "일정", "").unwrap();
        let db = lib.connection().unwrap();
        let snapshot = super::super::project(&db, &key).unwrap();
        assert_eq!(snapshot.quick, "변경");
        assert_eq!(snapshot.days.len(), 1);
        assert_eq!(snapshot.days["2026-10-02"], "기록");
        drop(db);
        let mut state = lib.notes_state_with_key(&key).unwrap();
        assert_eq!(state.notes.len(), 2);
        assert!(state.notes.iter().all(|n| n.pending));
        let month = state.notes.iter().find(|n| n.content.archived).unwrap();
        assert_eq!(month.id, "e77c626c-b5d1-5250-9336-8dd2f2df15fa");

        let mut copy = lib
            .notes_state_with_key(&key)
            .unwrap()
            .notes
            .into_iter()
            .find(|n| n.content.archived)
            .unwrap();
        copy.id = Uuid::new_v4().to_string();
        copy.content.updated_at = "2099-01-01T00:00:00Z".into();
        copy.content
            .items
            .as_mut()
            .unwrap()
            .retain(|i| i.id == "2026-10-02");
        copy.content.items.as_mut().unwrap()[0].text.clear();
        state.notes.push(copy);
        assert_eq!(
            day(&state, "2026-10-03", "", "새 일정").err(),
            Some(MemoError::Changed)
        );
    }
}
