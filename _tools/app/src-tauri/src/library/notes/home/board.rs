//! Native board commands operate on the original encrypted notes table.
//! The board only receives the public fields of supported, visible notes.
use super::super::{
    apply_draft, ledger, open_str, seal, valid_month_save, Content, Draft, Entry, Library, Stored,
    CHECKLIST, LEDGER, LEDGER_MONTH, TEXT,
};
use super::{MemoError, DAY_TITLE};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde_json::{json, Value};
use std::collections::HashSet;
use uuid::Uuid;
use zeroize::Zeroizing;
use MemoError::{Changed, Unavailable};

type Result<T> = std::result::Result<T, MemoError>;

pub(super) fn is_day(note: &Content) -> bool {
    note.kind() == CHECKLIST
        && note
            .title
            .strip_prefix(DAY_TITLE)
            .is_some_and(ledger::valid_month)
}

pub(super) fn project(row: &Row<'_>, id: &str, note: &Content) -> rusqlite::Result<Value> {
    let conflict: bool = row.get(4)?;
    let copy: bool = row.get(5)?;
    let mut out = json!({
        "id": id, "type":note.kind(), "title":note.title, "body":note.body,
        "color":note.color,"labels":note.labels,"pinned":note.pinned,
        "archived":note.archived,"deleted":note.deleted,
        "createdAt":note.created_at,"updatedAt":note.updated_at,
        "localRevision":row.get::<_,i64>(2)?, "pending":row.get::<_,bool>(3)?,
        "conflict":conflict, "conflictCopy":copy,"readOnly": conflict || copy
    });
    match note.kind() {
        CHECKLIST => {
            let mut items = note.items.clone().unwrap_or_default();
            for item in &mut items {
                item.extra.clear();
            }
            out["items"] = json!(items);
        }
        LEDGER | LEDGER_MONTH => {
            let mut clean = note.clone();
            ledger::clear_extra(&mut clean);
            out["income"] = json!(clean.income);
            if note.kind() == LEDGER {
                for rec in clean.recurring.iter_mut().flatten() {
                    for price in rec.price_history.iter_mut().flatten() {
                        price.extra.clear();
                    }
                }
                out["recurring"] = json!(clean.recurring.unwrap_or_default());
                out["planned"] = json!(clean.planned.unwrap_or_default());
                out["incomeDay"] = json!(note.income_day);
            } else {
                for entry in clean.entries.iter_mut().flatten() {
                    if let Some(reference) = &mut entry.recurring {
                        reference.extra.clear();
                    }
                }
                out["ledger"] = json!(note.ledger);
                out["month"] = json!(note.month);
                out["entries"] = json!(clean.entries.unwrap_or_default());
            }
        }
        _ => {}
    }
    Ok(out)
}

// Do not reveal the month notes of a concealed or unreadable parent ledger.
pub(super) fn filter_months(board: &mut Vec<Value>) {
    let visible: HashSet<_> = board
        .iter()
        .filter(|n| n["type"] == LEDGER && n["deleted"] != true)
        .filter_map(|n| n["id"].as_str().map(str::to_owned))
        .collect();
    board.retain(|n| {
        n["type"] != LEDGER_MONTH || n["ledger"].as_str().is_some_and(|id| visible.contains(id))
    });
}

pub(crate) fn apply(lib: &Library, command: Value) -> Result<String> {
    let key = Zeroizing::new(lib.notes_key().map_err(|_| Unavailable)?);
    board_apply_with_key(lib, &key, command)
}

// Check the displayed revision and write inside one transaction. A date
// change across months must commit both encrypted payloads or neither.
pub(in crate::library) fn board_apply_with_key(
    lib: &Library,
    key: &[u8],
    command: Value,
) -> Result<String> {
    let id = command["id"].as_str().ok_or(Unavailable)?;
    let revision = command["revision"].as_i64().ok_or(Unavailable)?;
    let op = command["op"].as_str().ok_or(Unavailable)?;
    if !id.is_empty() && revision <= 0 {
        return Err(Changed);
    }
    let id = if id.is_empty() && revision == 0 && op == "note" {
        fresh()
    } else {
        id.to_owned()
    };
    if matches!(op, "resolve" | "dismiss") {
        let row = lib
            .notes_state_with_key(key)
            .map_err(|_| Unavailable)?
            .notes
            .into_iter()
            .find(|n| n.id == id)
            .ok_or(Changed)?;
        if row.local_revision != revision
            || row.redacted
            || !matches!(row.content.kind(), TEXT | CHECKLIST | LEDGER | LEDGER_MONTH)
        {
            return Err(Changed);
        }
        match op {
            "resolve" if row.conflict => {
                lib.notes_resolve_with_key(key, &id, revision, true)
                    .map_err(|_| Changed)?;
            }
            "dismiss" if row.conflict_copy && !row.conflict => lib
                .notes_dismiss_conflict_copy(&id)
                .map_err(|_| Unavailable)?,
            _ => return Err(Changed),
        }
        return Ok(id);
    }
    let mut db = lib.connection().map_err(|_| Unavailable)?;
    let tx = db.transaction().map_err(|_| Unavailable)?;
    let writer = Writer {
        db: &tx,
        key,
        now: chrono::Utc::now().to_rfc3339(),
    };
    let old = writer.read(&id, Some(revision))?;
    if op == "note" {
        let change = note_patch(old.as_ref(), &command)?;
        writer.write(&id, old, change)?;
    } else {
        let ledger = old
            .filter(|n| n.kind() == LEDGER && !n.deleted)
            .ok_or(Unavailable)?;
        match op {
            "entry" => writer.entry(&id, &ledger, &command)?,
            "subscription" => {
                let change = subscription(&ledger, &command)?;
                writer.write(&id, Some(ledger), change)?;
            }
            "income" => {
                let change = patch(&command, &["income", "incomeDay"])?;
                writer.write(&id, Some(ledger), change)?;
            }
            _ => return Err(Unavailable),
        }
    }
    tx.commit().map_err(|_| Unavailable)?;
    Ok(id)
}

fn fresh() -> String {
    Uuid::new_v4().to_string()
}

struct Writer<'a> {
    db: &'a Connection,
    key: &'a [u8],
    now: String,
}

impl Writer<'_> {
    fn read(&self, id: &str, expected: Option<i64>) -> Result<Option<Content>> {
        Uuid::parse_str(id).map_err(|_| Unavailable)?;
        let row: Option<(String,i64,bool)> = self.db.query_row(
            "SELECT payload,local_revision,conflict IS NOT NULL OR conflict_copy FROM notes WHERE id=?",
            [id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|_|Unavailable)?;
        let Some((payload, revision, conflict)) = row else {
            return if expected.unwrap_or(0) == 0 {
                Ok(None)
            } else {
                Err(Changed)
            };
        };
        if expected.is_some_and(|v| v != revision) || conflict {
            return Err(Changed);
        }
        let Stored::Typed(note) = open_str(self.key, id, &payload).map_err(|_| Unavailable)? else {
            return Err(Unavailable);
        };
        if (note.concealed && !matches!(note.kind(), TEXT | CHECKLIST))
            || is_day(&note)
            || !matches!(note.kind(), TEXT | CHECKLIST | LEDGER | LEDGER_MONTH)
        {
            return Err(Unavailable);
        }
        Ok(Some(note))
    }

    // Use the same draft validation, fallback bodies, seals and operation
    // IDs as notes_save_with_key, with a strict revision check instead of a rebase.
    fn write(&self, id: &str, old: Option<Content>, draft: Draft) -> Result<()> {
        let next = apply_draft(old.clone(), draft, &self.now, || false).map_err(|_| Unavailable)?;
        if is_day(&next)
            || (next.kind() == LEDGER_MONTH
                && !valid_month_save(self.key, id, old.map(Stored::Typed).as_ref(), &next))
        {
            return Err(Unavailable);
        }
        let payload = serde_json::to_string(&seal(self.key, id, &next).map_err(|_| Unavailable)?)
            .map_err(|_| Unavailable)?;
        self.db.execute(
            "INSERT INTO notes(id,payload,operation_id) VALUES(?1,?2,?3)
             ON CONFLICT(id) DO UPDATE SET payload=excluded.payload,operation_id=excluded.operation_id,
             local_revision=notes.local_revision+1,dirty=1",
            params![id,payload,fresh()]).map_err(|_|Unavailable)?;
        Ok(())
    }

    fn entry(&self, ledger_id: &str, ledger: &Content, cmd: &Value) -> Result<()> {
        let input = &cmd["entry"];
        let entry_id = input["id"].as_str().ok_or(Unavailable)?;
        let source = cmd["monthId"].as_str().ok_or(Unavailable)?;
        let remove = cmd["remove"] == true;
        let mut previous = None;
        let mut entry = if entry_id.is_empty() {
            if remove || !source.is_empty() {
                return Err(Unavailable);
            }
            let recurring = if let Some(reference) = input.get("recurring").filter(|v| !v.is_null())
            {
                let id = reference["id"].as_str().ok_or(Unavailable)?;
                if !ledger.recurring.iter().flatten().any(|r| r.id == id) {
                    return Err(Changed);
                }
                Some(ledger::ChargeRef {
                    id: id.into(),
                    date: reference["date"].as_str().ok_or(Unavailable)?.into(),
                    extra: Default::default(),
                })
            } else {
                None
            };
            Entry {
                id: fresh(),
                created_at: self.now.clone(),
                recurring,
                name: String::new(),
                amount: 0,
                date: String::new(),
                money_in: false,
                planned: None,
                fork_of: None,
                extra: Default::default(),
            }
        } else {
            let revision = cmd["monthRevision"].as_i64().ok_or(Unavailable)?;
            let mut current = self.read(source, Some(revision))?.ok_or(Changed)?;
            if current.kind() != LEDGER_MONTH
                || current.ledger.as_deref() != Some(ledger_id)
                || current.deleted
            {
                return Err(Unavailable);
            }
            let entries = current.entries.as_mut().ok_or(Changed)?;
            let at = entries
                .iter()
                .position(|e| e.id == entry_id)
                .ok_or(Changed)?;
            let entry = entries.remove(at);
            previous = Some(current);
            entry
        };
        if !remove {
            let date = input["date"]
                .as_str()
                .filter(|d| ledger::valid_date(d))
                .ok_or(Unavailable)?;
            entry.date = date.to_owned();
            entry.name = input["name"].as_str().ok_or(Unavailable)?.trim().to_owned();
            entry.amount = input["amount"].as_u64().ok_or(Unavailable)?;
            entry.money_in = input
                .get("in")
                .map(|v| v.as_bool().ok_or(Unavailable))
                .transpose()?
                .unwrap_or(entry.money_in);
            if entry.money_in && (entry.recurring.is_some() || entry.planned.is_some()) {
                return Err(Unavailable);
            }
            let month = &date[..7];
            if let Some(current) = previous
                .as_mut()
                .filter(|n| n.month.as_deref() == Some(month))
            {
                current.entries.get_or_insert_with(Vec::new).push(entry);
            } else {
                let dest = ledger::month_id(self.key, ledger_id, month);
                let target = self.read(&dest, None)?;
                if target.as_ref().is_some_and(|n| {
                    n.kind() != LEDGER_MONTH
                        || n.deleted
                        || n.ledger.as_deref() != Some(ledger_id)
                        || n.month.as_deref() != Some(month)
                }) {
                    return Err(Unavailable);
                }
                let mut entries = target
                    .as_ref()
                    .and_then(|n| n.entries.clone())
                    .unwrap_or_default();
                if entries.iter().any(|e| {
                    e.id == entry.id
                        || (entry.recurring.is_some() && e.recurring == entry.recurring)
                }) {
                    return Err(Changed);
                }
                entries.push(entry);
                self.write(
                    &dest,
                    target,
                    Draft {
                        kind: Some(LEDGER_MONTH.into()),
                        ledger: Some(ledger_id.into()),
                        month: Some(month.to_owned()),
                        entries: Some(entries),
                        ..Draft::default()
                    },
                )?;
            }
        }
        if let Some(mut current) = previous {
            let entries = current.entries.take();
            self.write(
                source,
                Some(current),
                Draft {
                    entries,
                    ..Draft::default()
                },
            )?;
        }
        Ok(())
    }
}

fn copy_fields(to: &mut Value, from: &Value, keys: &[&str]) {
    for &key in keys {
        if let Some(value) = from.get(key) {
            to[key] = value.clone();
        }
    }
}

fn patch(cmd: &Value, keys: &[&str]) -> Result<Draft> {
    let mut value = json!({"id":"","expectedRevision":0});
    copy_fields(&mut value, cmd, keys);
    serde_json::from_value(value).map_err(|_| Unavailable)
}

fn note_patch(old: Option<&Content>, cmd: &Value) -> Result<Draft> {
    if let Some(n) = old {
        if n.kind() == LEDGER_MONTH {
            return Err(Unavailable);
        }
        if n.deleted {
            return if cmd["deleted"] == false {
                Ok(Draft {
                    deleted: Some(false),
                    ..Draft::default()
                })
            } else {
                Err(Unavailable)
            };
        }
    }
    let mut draft = patch(
        cmd,
        &[
            "title",
            "body",
            "type",
            "pinned",
            "archived",
            "deleted",
            "color",
            "labels",
            "concealed",
        ],
    )?;
    let kind = draft
        .kind
        .as_deref()
        .or_else(|| old.map(Content::kind))
        .unwrap_or(TEXT);
    if !matches!(kind, TEXT | CHECKLIST | LEDGER) || (kind == LEDGER && draft.concealed.is_some()) {
        return Err(Unavailable);
    }
    if let Some(items) = cmd.get("items") {
        if kind != CHECKLIST {
            return Err(Unavailable);
        }
        let mut order = String::new();
        let mut list = vec![];
        for input in items.as_array().ok_or(Unavailable)? {
            let id = input["id"].as_str().unwrap_or_default();
            order = input["order"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| after(&order));
            list.push(super::super::Item {
                id: if id.is_empty() { fresh() } else { id.into() },
                text: input["text"].as_str().ok_or(Unavailable)?.into(),
                checked: input["checked"] == true,
                order: order.clone(),
                extra: Default::default(),
            });
        }
        draft.items = Some(list);
    }
    Ok(draft)
}

// Same base-62 append key used by keyBetween(last, null) in notes/model.ts.
pub(in crate::library) fn after(last: &str) -> String {
    const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    for (i, ch) in last.bytes().enumerate() {
        if let Some(next) = DIGITS
            .iter()
            .position(|&d| d == ch)
            .and_then(|pos| DIGITS.get(pos + 1))
        {
            return format!("{}{}", &last[..i], *next as char);
        }
    }
    format!("{last}V")
}

fn subscription(ledger: &Content, cmd: &Value) -> Result<Draft> {
    let input = &cmd["recurring"];
    let id = input["id"].as_str().ok_or(Unavailable)?;
    let mut list = ledger.recurring.clone().unwrap_or_default();
    if cmd["keepOnly"] == true {
        // Keep the chosen row in its original position and preserve its identity
        // and price history. Only this fork group belongs to the resolution.
        let chosen = list.iter().find(|r| r.id == id).ok_or(Changed)?;
        if chosen.fork_of.is_none() && !list.iter().any(|r| r.fork_of.as_deref() == Some(id)) {
            return Err(Changed);
        }
        let group = chosen.fork_of.as_deref().unwrap_or(id).to_owned();
        list.retain_mut(|row| {
            if row.id == id {
                row.fork_of = None;
                true
            } else {
                row.id != group && row.fork_of.as_deref() != Some(group.as_str())
            }
        });
        return Ok(Draft {
            recurring: Some(list),
            ..Draft::default()
        });
    }
    let initial = if id.is_empty() {
        None
    } else {
        let at = list.iter().position(|r| r.id == id).ok_or(Changed)?;
        Some(list.remove(at))
    };
    if cmd["remove"] == true {
        if initial.is_none() {
            return Err(Unavailable);
        }
    } else {
        let mut value = if let Some(old) = &initial {
            serde_json::to_value(old).map_err(|_| Unavailable)?
        } else {
            let last = list.iter().map(|r| r.order.as_str()).max().unwrap_or("");
            json!({"id":fresh(),"order":after(last)})
        };
        copy_fields(
            &mut value,
            input,
            &[
                "name",
                "amount",
                "start",
                "unit",
                "every",
                "trial",
                "until",
                "memo",
                "remindDays",
                "trialFrom",
            ],
        );
        let mut item: ledger::Recurring = serde_json::from_value(value).map_err(|_| Unavailable)?;
        item.name = item.name.trim().to_owned();
        if item.name.is_empty() {
            return Err(Unavailable);
        }
        if !item.trial && item.trial_from.is_some() {
            item.trial_from = Some(None);
        }
        if let Some(old) = initial.filter(|r| r.amount != item.amount) {
            let effective = input
                .get("effective")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| chrono::Local::now().date_naive().to_string());
            item.price_history
                .get_or_insert_with(Vec::new)
                .push(ledger::PriceHistoryEntry {
                    until: effective,
                    amount: old.amount,
                    extra: Default::default(),
                });
        }
        list.push(item);
    }
    Ok(Draft {
        recurring: Some(list),
        ..Draft::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_only_resolves_one_subscription_group_in_one_revision() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let key = [11; 32];
        let id = fresh();
        let original = fresh();
        let copy = fresh();
        let separate = fresh();
        let mut rows = vec![];
        for (i, item) in [&original, &copy, &separate].iter().enumerate() {
            let mut row = json!({"id":item,"name":"구독","order":format!("V{i}"),"amount":2000+i,"unit":"month","every":1,"start":"2026-10-02"});
            if i == 1 {
                row["forkOf"] = json!(original);
            }
            rows.push(row);
        }
        library.notes_save_with_key(&key,serde_json::from_value(json!({"id":id,"type":"ledger","expectedRevision":0,"title":"구독","recurring":rows})).unwrap()).unwrap();
        let cmd = json!({"op":"subscription","id":id,"revision":1,"keepOnly":true,"recurring":{"id":copy}});
        board_apply_with_key(&library, &key, cmd).unwrap();
        let snap = super::super::project(&library.connection().unwrap(), &key).unwrap();
        let note = &snap.board[0];
        assert_eq!(note["localRevision"], 2);
        let kept = note["recurring"].as_array().unwrap();
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0]["id"], copy);
        assert_eq!(kept[0]["amount"], 2001);
        assert!(kept[0].get("forkOf").is_none());
        assert_eq!(kept[1]["id"], separate);
    }

    #[test]
    fn board_preserves_price_history_and_moves_one_charge_between_months() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let key = [11; 32];
        let save = |command| board_apply_with_key(&library, &key, command);
        let board = || {
            super::super::project(&library.connection().unwrap(), &key)
                .unwrap()
                .board
        };
        let id = save(json!({"op":"note","type":"ledger","title":"가계부","id":"","revision":0}))
            .unwrap();
        let add = json!({"op":"subscription","id":id,"revision":1,"recurring":{
            "id":"","name":"월간지","start":"2026-10-31","every":1,"unit":"month","amount":1000
        }});
        save(add.clone()).unwrap();
        assert_eq!(save(add), Err(Changed));
        let item = board()[0]["recurring"][0]["id"].clone();
        save(
            json!({"op":"subscription","id":id,"revision":2,"recurring":{
                "id":item,"amount":1500,"effective":"2026-11-01","until":"2026-12-01"
            }}),
        )
        .unwrap();
        assert_eq!(
            board()[0]["recurring"][0]["priceHistory"],
            json!([{"until":"2026-11-01","amount":1000}])
        );
        let charge = json!({"id":item,"date":"2026-10-31"});
        save(
            json!({"op":"entry","id":id,"revision":3,"monthId":"","entry":{
                "id":"","date":"2026-10-31","name":"월간지","amount":1000,"recurring":charge
            }}),
        )
        .unwrap();
        let source = ledger::month_id(&key, &id, "2026-10");
        let list = board();
        let entry = &list.iter().find(|n| n["id"] == source).unwrap()["entries"][0];
        save(
            json!({"op":"entry","id":id,"revision":3,"monthId":source,"monthRevision":1,
                "entry":{"id":entry["id"],"name":"월간지","date":"2026-11-01","amount":1200}
            }),
        )
        .unwrap();
        let list = board();
        assert_eq!(
            list.iter().find(|n| n["id"] == source).unwrap()["entries"],
            json!([])
        );
        let moved = &list.iter().find(|n| n["month"] == "2026-11").unwrap()["entries"][0];
        assert_eq!(moved["id"], entry["id"]);
        assert_eq!(moved["recurring"], charge);
        assert_eq!(moved["amount"], 1200);
    }

    #[test]
    fn board_recovers_an_edited_memo_from_trash_without_replacing_the_body() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let key = [15; 32];
        let save = |command| board_apply_with_key(&library, &key, command);
        let id =
            save(json!({"op":"note","id":"","revision":0,"title":"책","body":"읽기"})).unwrap();
        save(json!({"op":"note","id":id,"revision":1,"body":"읽음","deleted":true})).unwrap();
        save(json!({"op":"note","id":id,"revision":2,"deleted":false})).unwrap();
        let snapshot = super::super::project(&library.connection().unwrap(), &key).unwrap();
        assert_eq!(snapshot.board[0]["body"], "읽음");
        assert_eq!(snapshot.board[0]["deleted"], false);
    }
}
