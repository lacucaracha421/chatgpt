//! Notes board. Only the account worker persists drafts. Keep the revision
//! captured at open until the user explicitly saves or closes the editor.
pub(crate) mod sections;
use crate::{Board, NoteScope, NoteTask, NoteTile, NoteUI, Trial};
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::collections::BTreeMap;
use std::rc::Rc;

const COLORS: [&str; 9] = [
    "", "red", "orange", "amber", "green", "teal", "blue", "indigo", "pink",
];

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(rows)))
}

fn text<'a>(row: &'a Value, field: &str) -> &'a str {
    row[field].as_str().unwrap_or_default()
}

fn task(line: &str) -> Option<(bool, &str)> {
    let line = line.trim_start();
    let marker = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .or_else(|| line.strip_prefix("+ "))?;
    let mark = marker.get(..3)?;
    matches!(mark, "[ ]" | "[x]" | "[X]").then(|| {
        (
            mark != "[ ]",
            marker[3..].strip_prefix(' ').unwrap_or(&marker[3..]),
        )
    })
}

fn task_line(checked: bool, title: &str) -> String {
    format!("- [{}] {}", if checked { "x" } else { " " }, title)
}

fn tasks(ui: &NoteUI) {
    let body = ui.get_body();
    let mut fence = sections::Fence::default();
    let mut only_tasks = true;
    let rows: Vec<_> = body
        .lines()
        .enumerate()
        .filter_map(|(i, line)| {
            if fence.inside(line) {
                only_tasks = false;
                return None;
            }
            if let Some(title) = sections::heading(line) {
                return Some(NoteTask {
                    heading: true,
                    checked: false,
                    title: title.into(),
                    line: i as i32,
                });
            }
            if let Some((checked, title)) = task(line) {
                return Some(NoteTask {
                    heading: false,
                    checked,
                    title: title.into(),
                    line: i as i32,
                });
            }
            if !line.trim().is_empty() {
                only_tasks = false;
            }
            None
        })
        .collect();
    ui.set_todo(only_tasks && rows.iter().any(|r| !r.heading));
    ui.set_completed(rows.iter().filter(|r| r.checked).count() as i32);
    ui.set_tasks(model(rows));
}

fn visible_kind(n: &Value) -> Option<&str> {
    let kind = n["type"].as_str().unwrap_or("text");
    if !matches!(kind, "text" | "checklist" | "ledger")
        || n["redacted"] == true
        || (kind == "checklist" && text(n, "title").starts_with("달력 메모 "))
    {
        return None;
    }
    Some(kind)
}

// Only project already available titles. Opening Find must never unlock or sync a vault.
pub fn titles(rows: &[Value]) -> ModelRc<crate::NoteTitle> {
    model(
        rows.iter()
            .filter_map(|n| {
                visible_kind(n)?;
                if n["deleted"] == true || n["concealed"] == true {
                    return None;
                }
                let title = text(n, "title").trim();
                Some(crate::NoteTitle {
                    id: n["id"].as_str()?.into(),
                    name: if title.is_empty() {
                        "제목 없는 메모"
                    } else {
                        title
                    }
                    .into(),
                })
            })
            .collect(),
    )
}

fn tile(n: &Value, rows: &[Value], today: chrono::NaiveDate) -> Option<NoteTile> {
    let kind = visible_kind(n)?;
    let mut body = String::new();
    if kind == "checklist" {
        let mut items: Vec<_> = n["items"].as_array()?.iter().collect();
        items.sort_by_key(|i| (text(i, "order"), text(i, "id")));
        body = items
            .iter()
            .map(|i| task_line(i["checked"] == true, text(i, "text")))
            .collect::<Vec<_>>()
            .join("\n");
        if body.is_empty() {
            body = "- [ ] ".into();
        }
    } else if kind == "text" {
        body = text(n, "body").to_owned();
    }
    let mut preview = body
        .lines()
        .take(12)
        .map(|line| match task(line) {
            Some((done, title)) => format!("{}  {title}", if done { "●" } else { "○" }),
            None => line.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut summary = String::new();
    if kind == "ledger" && n["deleted"] != true {
        let ledger: Vec<_> = rows
            .iter()
            .filter(|row| row["id"] == n["id"] || row["ledger"] == n["id"])
            .cloned()
            .collect();
        let info = crate::home_ledger::detail(&ledger, today, today, false);
        summary = info.expense;
        preview = info
            .subscriptions
            .first()
            .map(|s| {
                s.label.split_once('\n').map_or_else(
                    || s.label.clone(),
                    |(name, when)| format!("다음 결제 {when} · {name}"),
                )
            })
            .unwrap_or_else(|| "구독 없음".into());
    }
    let labels: Vec<_> = n["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let stamp = text(n, "updatedAt");
    let date = chrono::DateTime::parse_from_rfc3339(stamp)
        .map(|v| {
            v.with_timezone(&chrono::Local)
                .format("%Y.%m.%d")
                .to_string()
        })
        .unwrap_or_default();
    Some(NoteTile {
        id: text(n, "id").into(),
        revision: n["localRevision"]
            .as_i64()
            .unwrap_or_default()
            .to_string()
            .into(),
        title: text(n, "title").into(),
        body: body.into(),
        labels: labels.join(", ").into(),
        stamp: stamp.into(),
        created: text(n, "createdAt").into(),
        date: date.into(),
        preview: preview.into(),
        summary: summary.into(),
        pinned: n["pinned"] == true,
        archived: n["archived"] == true,
        deleted: n["deleted"] == true,
        ledger: kind == "ledger",
        locked: n["readOnly"] == true || n["conflict"] == true || n["conflictCopy"] == true,
        tint: COLORS
            .iter()
            .position(|&v| v == text(n, "color"))
            .unwrap_or_default() as i32,
        checklist: kind == "checklist",
        concealed: n["concealed"] == true,
        conflict: n["conflict"] == true,
        copy: n["conflictCopy"] == true,
    })
}

pub fn present(app: &Trial, rows: &[Value], hidden: &[Value]) {
    let ui = app.global::<NoteUI>();
    let today = app
        .get_month_view()
        .today
        .as_str()
        .parse::<chrono::NaiveDate>()
        .unwrap_or_else(|_| chrono::Local::now().date_naive());
    let mut notes: Vec<_> = rows.iter().filter_map(|n| tile(n, rows, today)).collect();
    // The list model must not carry hidden bodies or labels, even for filtering.
    notes.extend(hidden.iter().filter_map(|n| {
        let mut item = tile(n, &[], today)?;
        item.body = Default::default();
        item.labels = Default::default();
        item.preview = "내용 숨김".into();
        Some(item)
    }));
    notes.sort_by(|a, b| b.stamp.cmp(&a.stamp).then(a.id.cmp(&b.id)));
    let mut scopes = vec!["모든 메모", "고정", "보관함", "휴지통", "내용 숨김"]
        .into_iter()
        .map(|title| NoteScope {
            title: title.into(),
            count: 0,
        })
        .collect::<Vec<_>>();
    let mut labels = BTreeMap::new();
    for note in &notes {
        if note.concealed && !note.deleted {
            scopes[4].count += 1;
        }
        if note.deleted {
            scopes[3].count += 1;
        } else if note.archived {
            scopes[2].count += 1;
        } else {
            scopes[0].count += 1;
            if note.pinned {
                scopes[1].count += 1;
            }
            for label in note.labels.split(", ").filter(|s| !s.is_empty()) {
                *labels.entry(label.to_owned()).or_insert(0) += 1;
            }
        }
    }
    scopes.extend(labels.into_iter().map(|(title, count)| NoteScope {
        title: title.into(),
        count,
    }));
    let prior = ui.get_scope_id();
    let selected = ui.get_scopes().row_data(prior as usize);
    if prior >= 5 {
        ui.set_scope_id(
            scopes
                .iter()
                .enumerate()
                .skip(5)
                .find(|(_, s)| selected.as_ref().is_some_and(|p| p.title == s.title))
                .map_or(0, |(i, _)| i as i32),
        );
    }
    ui.set_scopes(model(scopes));
    ui.set_all_notes(model(notes));
    filter(&ui);
}

pub fn ledger_review(app: &Trial, rows: &[Value]) {
    let ledger = app.global::<Board>().get_ledger_id();
    let issue = rows.iter().find(|n| {
        !ledger.is_empty()
            && (n["id"] == ledger.as_str() || n["ledger"] == ledger.as_str())
            && (n["conflict"] == true || n["conflictCopy"] == true)
    });
    app.global::<NoteUI>().set_ledger_review(
        issue
            .map(|n| NoteTile {
                id: text(n, "id").into(),
                revision: n["localRevision"].to_string().into(),
                title: text(n, "month").into(),
                conflict: n["conflict"] == true,
                copy: n["conflictCopy"] == true,
                ..Default::default()
            })
            .unwrap_or_default(),
    );
}

fn filter(ui: &NoteUI) {
    let scope = ui.get_scope_id();
    let label = ui
        .get_scopes()
        .row_data(scope as usize)
        .unwrap_or_default()
        .title;
    let query = ui.get_query().trim().to_lowercase();
    let mut result: Vec<_> = ui
        .get_all_notes()
        .iter()
        .filter(|n| {
            let active = !n.archived && !n.deleted;
            let inside = match scope {
                0 => active,
                1 => active && n.pinned,
                2 => n.archived && !n.deleted,
                3 => n.deleted,
                4 => n.concealed && !n.deleted,
                _ => active && n.labels.split(", ").any(|s| s == label.as_str()),
            };
            inside
                && match ui.get_kind() {
                    1 => !n.ledger,
                    2 => n.ledger,
                    _ => true,
                }
                && (query.is_empty()
                    || n.title.to_lowercase().contains(&query)
                    || !n.concealed
                        && [&n.body, &n.labels, &n.preview]
                            .iter()
                            .any(|s| s.to_lowercase().contains(&query)))
        })
        .collect();
    if scope == 0 {
        result.sort_by_key(|n| !n.pinned);
    }
    ui.set_pin_count(if scope == 0 {
        result.iter().take_while(|n| n.pinned).count() as i32
    } else {
        0
    });
    ui.set_tiles(model(result));
}

pub fn open_requested(app: &Trial) {
    let board = app.global::<Board>();
    let id = board.get_requested_note();
    if id.is_empty() {
        return;
    }
    board.set_requested_note(Default::default());
    let ui = app.global::<NoteUI>();
    let found = ui
        .get_all_notes()
        .iter()
        .find(|n| n.id == id && !n.deleted && !n.concealed);
    match found {
        Some(n) if n.ledger => board.set_ledger_id(id),
        Some(n) => edit(app, n),
        None => board.set_error("메모를 찾을 수 없음".into()),
    }
}

fn edit(app: &Trial, n: NoteTile) {
    let ui = app.global::<NoteUI>();
    ui.set_title(n.title.clone());
    ui.set_body(n.body.clone());
    ui.set_labels(n.labels.clone());
    ui.set_pinned(n.pinned);
    ui.set_concealed(n.concealed);
    ui.set_tint(n.tint);
    ui.set_current(n);
    tasks(&ui);
    ui.set_editing(true);
}

fn close(app: &Trial) {
    let ui = app.global::<NoteUI>();
    sections::close(&ui);
    ui.set_editing(false);
    ui.set_current(Default::default());
    ui.set_title(Default::default());
    ui.set_body(Default::default());
    ui.set_labels(Default::default());
    ui.set_tasks(Default::default());
    ui.set_todo(false);
    ui.set_completed(0);
}

pub fn back(app: &Trial) -> bool {
    let ui = app.global::<NoteUI>();
    if ui.get_sections_open() {
        if ui.get_move_line() >= 0 {
            ui.set_move_line(-1);
        } else {
            sections::close(&ui);
        }
        return true;
    }
    if ui.get_editing() {
        if !app.global::<Board>().get_dirty() {
            close(app);
        }
        return true;
    }
    if !ui.get_query().is_empty() {
        ui.set_query(Default::default());
        filter(&ui);
        return true;
    }
    false
}

pub fn clear(app: &Trial) {
    close(app);
    let ui = app.global::<NoteUI>();
    ui.set_query(Default::default());
    ui.set_all_notes(Default::default());
    ui.set_tiles(Default::default());
    ui.set_scopes(Default::default());
    ui.set_kind(0);
    ui.set_scope_id(0);
    ui.set_pin_count(0);
    ui.set_ledger_review(Default::default());
}

pub fn saved(app: &Trial, _id: &str) {
    app.global::<Board>().set_dirty(false);
    close(app);
}

fn submit(app: &Trial, action: &str) {
    let ui = app.global::<NoteUI>();
    let board = app.global::<Board>();
    let n = ui.get_current();
    if !ui.get_editing() || !board.get_writable() || board.get_busy() || n.locked {
        return;
    }
    let mut command = json!({"op":"note","id":n.id.as_str(),"revision":n.revision.parse::<i64>().unwrap_or_default()});
    if !n.deleted && !n.ledger {
        if !n.checklist || ui.get_body() != n.body {
            if n.id.is_empty() || n.checklist {
                command["type"] = json!("text");
            }
            command["body"] = json!(ui.get_body().as_str());
        }
        command["title"] = json!(ui.get_title().as_str());
        command["pinned"] = json!(ui.get_pinned());
        if ui.get_concealed() != n.concealed {
            command["concealed"] = json!(ui.get_concealed());
        }
        if n.labels != ui.get_labels() {
            let labels = ui.get_labels();
            let mut unique = Vec::new();
            for s in labels.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                if !unique.contains(&s) {
                    unique.push(s);
                }
            }
            command["labels"] = json!(unique);
        }
        if n.tint != ui.get_tint() {
            let tint = ui.get_tint() as usize;
            command["color"] = if tint == 0 {
                Value::Null
            } else {
                json!(COLORS[tint])
            };
        }
    }
    match action {
        "archive" => command["archived"] = json!(!n.archived),
        "trash" => command["deleted"] = json!(!n.deleted),
        _ if n.deleted || !board.get_dirty() => return,
        _ => {}
    }
    crate::board::submit(app, command);
}

pub fn attach(app: &Trial, concealed: impl Fn(&str) -> Option<Value> + 'static) {
    let ui = app.global::<NoteUI>();
    let weak = app.as_weak();
    sections::attach(app);
    ui.on_refresh(move || filter(&weak.unwrap().global::<NoteUI>()));
    let weak = app.as_weak();
    ui.on_scope(move |scope| {
        let app = weak.unwrap();
        let ui = app.global::<NoteUI>();
        if app.global::<Board>().get_dirty() {
            return;
        }
        close(&app);
        if !app.global::<Board>().get_ledger_id().is_empty() {
            crate::finance::clear(&app);
            app.global::<Board>().set_ledger_id(Default::default());
            app.global::<Board>()
                .set_writable(!app.get_library() || app.get_notes_writable());
        }
        ui.set_scope_id(scope);
        ui.set_query(Default::default());
        ui.set_kind(0);
        filter(&ui);
    });
    let weak = app.as_weak();
    ui.on_select(move |id| {
        let app = weak.unwrap();
        let ui = app.global::<NoteUI>();
        if app.global::<Board>().get_busy() || app.global::<Board>().get_dirty() {
            return;
        }
        let found = ui.get_all_notes().iter().find(|n| n.id == id);
        if let Some(n) = found {
            if n.concealed {
                if let Some(full) = concealed(&id)
                    .and_then(|row| tile(&row, &[], chrono::Local::now().date_naive()))
                {
                    edit(&app, full);
                }
            } else if n.ledger && !n.deleted {
                app.global::<Board>().invoke_open_ledger(id);
            } else {
                edit(&app, n);
            }
        }
    });
    let weak = app.as_weak();
    ui.on_create(move |kind| {
        let app = weak.unwrap();
        let ui = app.global::<NoteUI>();
        let board = app.global::<Board>();
        if board.get_busy() || board.get_dirty() || ui.get_editing() || !board.get_ledger_id().is_empty() {
            return;
        }
        if kind == "ledger" {
            let ledger = ui.get_all_notes().iter().filter(|n| n.ledger)
                .min_by(|a,b| (a.deleted,&a.created).cmp(&(b.deleted,&b.created)));
            if let Some(n) = ledger {
                ui.invoke_select(n.id);
            } else if board.get_writable() {
                let new_ledger = json!({"op":"note","id":"","revision":0,"title":"가계부","type":"ledger","pinned":true});
                crate::board::submit(&app, new_ledger);
            }
        } else if board.get_writable() {
            ui.invoke_scope(0);
            edit(&app, NoteTile::default());
        }
    });
    let weak = app.as_weak();
    ui.on_save(move || submit(&weak.unwrap(), "save"));
    let weak = app.as_weak();
    ui.on_review(move || {
        let app=weak.unwrap();
        let board=app.global::<Board>();
        let ui=app.global::<NoteUI>();
        if !board.get_can_review() || board.get_busy() || board.get_dirty(){return;}
        let n=if !board.get_ledger_id().is_empty(){ui.get_ledger_review()}else{ui.get_current()};
        let op=if n.conflict{"resolve"}else if n.copy{"dismiss"}else{return};
        crate::board::submit(&app,json!({"op":op,"id":n.id.as_str(),"revision":n.revision.parse::<i64>().unwrap_or_default()}));
    });
    let weak = app.as_weak();
    ui.on_manage(move |action| submit(&weak.unwrap(), &action));
    let weak = app.as_weak();
    ui.on_mode(move |todo| {
        let app = weak.unwrap();
        let ui = app.global::<NoteUI>();
        if todo == ui.get_todo() {
            return;
        }
        let body = ui.get_body();
        let mut lines = Vec::new();
        let mut fence = sections::Fence::default();
        for line in body.lines() {
            if fence.inside(line) || sections::heading(line).is_some() {
                lines.push(line.to_owned());
            } else if todo && task(line).is_none() {
                lines.push(task_line(false, line));
            } else if !todo {
                lines.push(task(line).map_or(line, |(_, s)| s).to_owned());
            } else {
                lines.push(line.to_owned());
            }
        }
        if todo && !lines.iter().any(|s| task(s).is_some()) {
            lines.push(task_line(false, ""));
        }
        ui.set_body(lines.join("\n").into());
        tasks(&ui);
        app.global::<Board>().set_dirty(true);
    });
    let weak = app.as_weak();
    ui.on_update_task(move |index, op, title| {
        let app = weak.unwrap();
        let ui = app.global::<NoteUI>();
        let mut lines: Vec<_> = ui.get_body().lines().map(str::to_owned).collect();
        let i = index as usize;
        if op == "add" {
            lines.insert(i.saturating_add(1).min(lines.len()), task_line(false, ""));
        } else if let Some(line) = lines.get_mut(i) {
            let Some((checked, old)) = task(line) else {
                return;
            };
            match op.as_str() {
                "toggle" => *line = task_line(!checked, old),
                "remove" => {
                    lines.remove(i);
                    if lines.is_empty() {
                        lines.push(task_line(false, ""));
                    }
                }
                _ => *line = task_line(checked, &title),
            }
        } else {
            return;
        }
        ui.set_body(lines.join("\n").into());
        if op != "edit" {
            tasks(&ui);
        }
        app.global::<Board>().set_dirty(true);
    });
}
