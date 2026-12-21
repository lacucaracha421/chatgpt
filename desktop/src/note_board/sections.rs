//! Section tools edit the same Markdown body as the original client.
//! No sidecar metadata or access to the contents of a dropped file.
use super::{model, task, task_line, tasks, Board, NoteTask, NoteUI, Trial};
use slint::ComponentHandle;
use std::{cell::RefCell, rc::Rc};

type Deleted = Rc<RefCell<Option<(usize, Section)>>>;

#[derive(Default)]
struct Section {
    header: String,
    title: String,
    lines: Vec<Row>,
}
struct Row {
    raw: String,
    fenced: bool,
}

pub(super) fn heading(raw: &str) -> Option<&str> {
    let trimmed = raw.trim_start_matches(' ');
    let content = trimmed.trim_start_matches('#');
    if raw.len() - trimmed.len() > 3
        || !(1..=6).contains(&(trimmed.len() - content.len()))
        || !(content.is_empty() || content.starts_with([' ', '\t']))
    {
        return None;
    }
    let title = content.trim();
    let without = title.trim_end_matches('#');
    Some(if without.is_empty() || without.ends_with([' ', '\t']) {
        without.trim_end()
    } else {
        title
    })
}

#[derive(Default)]
pub(super) struct Fence(Option<(char, usize)>);
impl Fence {
    pub(super) fn inside(&mut self, line: &str) -> bool {
        if let Some((mark, n)) = self.0 {
            let value = line.trim();
            if value.len() >= n && value.trim_matches(mark).is_empty() {
                self.0 = None;
            }
            return true;
        }
        let text = line.trim_start_matches(' ');
        if line.len() - text.len() <= 3 {
            if let Some(mark @ ('`' | '~')) = text.chars().next() {
                let rest = text.trim_start_matches(mark);
                let count = text.len() - rest.len();
                if count >= 3 && (mark != '`' || !rest.contains(mark)) {
                    self.0 = Some((mark, count));
                    return true;
                }
            }
        }
        false
    }
}

fn parse(body: &str) -> Vec<Section> {
    let mut groups = vec![Section::default()];
    let mut fence = Fence::default();
    for chunk in body.split_inclusive('\n') {
        let line = chunk.trim_end_matches(['\r', '\n']);
        let fenced = fence.inside(line);
        if let Some(title) = heading(line).filter(|_| !fenced) {
            groups.push(Section {
                header: chunk.into(),
                title: title.to_owned(),
                ..Default::default()
            });
        } else {
            groups.last_mut().unwrap().lines.push(Row {
                raw: chunk.into(),
                fenced,
            });
        }
    }
    groups
}

fn render(groups: &[Section], eol: &str) -> String {
    let mut body = String::new();
    for group in groups {
        for raw in std::iter::once(&group.header)
            .filter(|s| !s.is_empty())
            .chain(group.lines.iter().map(|r| &r.raw))
        {
            if !body.is_empty() && !body.ends_with('\n') {
                body.push_str(eol);
            }
            body.push_str(raw);
        }
    }
    body
}

fn present(ui: &NoteUI, groups: &[Section], index: usize) {
    let group = &groups[index];
    ui.set_section_index(index as i32);
    ui.set_section_name(group.title.as_str().into());
    ui.set_section_names(model(
        groups
            .iter()
            .enumerate()
            .map(|(i, s)| {
                if i == 0 {
                    "첫 부분"
                } else if s.title.is_empty() {
                    "제목 없는 섹션"
                } else {
                    &s.title
                }
                .into()
            })
            .collect(),
    ));
    ui.set_section_rows(model(
        group
            .lines
            .iter()
            .enumerate()
            .map(|(i, line)| NoteTask {
                line: i as i32,
                title: line.raw.trim_end().into(),
                checked: false,
                heading: line.fenced || line.raw.trim().is_empty(),
            })
            .collect(),
    ));
    ui.set_move_line(-1);
}

pub(super) fn close(ui: &NoteUI) {
    ui.set_sections_open(false);
    ui.set_section_name(Default::default());
    ui.set_section_notice(Default::default());
    ui.set_section_rows(Default::default());
    ui.set_section_names(Default::default());
    ui.set_section_undo(false);
    ui.set_move_line(-1);
}

fn apply(app: &Trial, op: &str, index: i32, files: Vec<String>, removed: &Deleted) {
    let ui = app.global::<NoteUI>();
    if op == "close" {
        close(&ui);
        return;
    }
    if !app.get_board_open()
        || app.get_private_mode()
        || !ui.get_editing()
        || !ui.get_unlocked()
        || ui.get_current().ledger
        || !app.global::<crate::Vault>().get_page().is_empty()
        || app.global::<Board>().get_confirm()
    {
        return;
    }
    let original = ui.get_body();
    let eol = if original.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut groups = parse(&original);
    let mut at = if ui.get_sections_open() {
        (ui.get_section_index() as usize).min(groups.len() - 1)
    } else {
        groups.len() - 1
    };
    let target = index as usize;
    ui.set_section_notice(Default::default());
    match op {
        "open" => {
            present(&ui, &groups, at);
            ui.set_sections_open(true);
            return;
        }
        "file" => {
            for path in files {
                let raw = if ui.get_todo() {
                    task_line(false, &path)
                } else {
                    path
                };
                groups[at].lines.push(Row { raw, fenced: false });
            }
        }
        _ if !ui.get_sections_open() => return,
        "choose" if target < groups.len() => {
            if let Ok(i) = usize::try_from(ui.get_move_line()) {
                if target != at && groups[at].lines.get(i).is_some_and(|r| !r.fenced) {
                    let row = groups[at].lines.remove(i);
                    groups[target].lines.push(row);
                    ui.set_section_notice("항목 이동 완료".into());
                }
            }
            at = target;
        }
        "copy" => {
            let text = if ui.get_todo() {
                groups[at]
                    .lines
                    .iter()
                    .filter_map(|r| {
                        task(r.raw.trim_end())
                            .filter(|(done, _)| !done)
                            .map(|(_, s)| format!("- {s}"))
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                let value = groups[at]
                    .lines
                    .iter()
                    .map(|r| r.raw.as_str())
                    .collect::<String>();
                if at + 1 < groups.len() {
                    value
                        .strip_suffix("\r\n")
                        .or_else(|| value.strip_suffix('\n'))
                        .unwrap_or(&value)
                        .to_owned()
                } else {
                    value
                }
            };
            ui.set_section_notice(
                if text.is_empty() {
                    "복사할 내용 없음"
                } else if app.global::<crate::AssetActions>().invoke_copy(text.into()) {
                    "섹션 복사 완료"
                } else {
                    "복사 실패"
                }
                .into(),
            );
            return;
        }
        "add" => {
            let mut title = "새 섹션".to_string();
            let mut n = 2;
            while groups.iter().any(|g| g.title == title) {
                title = format!("새 섹션 {n}");
                n += 1;
            }
            let mut next = Section {
                header: format!("## {title}{eol}"),
                title,
                ..Default::default()
            };
            if ui.get_todo() {
                next.lines.push(Row {
                    raw: "- [ ] ".into(),
                    fenced: false,
                });
            }
            at += 1;
            groups.insert(at, next);
        }
        "rename" if at > 0 => {
            let name = ui.get_section_name();
            let name = name.trim();
            if name.is_empty() {
                ui.set_section_notice("섹션 이름 입력 필요".into());
                return;
            }
            let old = &groups[at].header;
            let prefix = old.trim_start_matches(' ').trim_start_matches('#');
            let suffix = if old.ends_with("\r\n") {
                "\r\n"
            } else if old.ends_with('\n') {
                "\n"
            } else {
                ""
            };
            groups[at].header = format!("{} {name}{suffix}", &old[..old.len() - prefix.len()]);
            groups[at].title = name.into();
        }
        "up" if at > 1 => {
            groups.swap(at, at - 1);
            at -= 1;
        }
        "down" if at > 0 && at + 1 < groups.len() => {
            groups.swap(at, at + 1);
            at += 1;
        }
        "undo" if ui.get_section_undo() => {
            if let Some((pos, section)) = removed.borrow_mut().take() {
                at = pos.min(groups.len());
                groups.insert(at, section);
                ui.set_section_undo(false);
                ui.set_section_notice("섹션 복원 완료".into());
            }
        }
        "delete" if at > 0 => {
            removed.replace(Some((at, groups.remove(at))));
            ui.set_section_undo(true);
            let ticket = ui.get_section_ticket().wrapping_add(1);
            ui.set_section_ticket(ticket);
            let weak = app.as_weak();
            let pending = removed.clone();
            slint::Timer::single_shot(std::time::Duration::from_secs(8), move || {
                if let Some(app) = weak.upgrade() {
                    let ui = app.global::<NoteUI>();
                    if ui.get_section_ticket() == ticket {
                        pending.borrow_mut().take();
                        ui.set_section_undo(false);
                    }
                }
            });
            at = at.min(groups.len() - 1);
        }
        _ => return,
    }
    let result = render(&groups, eol);
    if original.as_str() != result {
        ui.set_body(result.into());
        tasks(&ui);
        app.global::<Board>().set_dirty(true);
    }
    if ui.get_sections_open() {
        present(&ui, &groups, at);
    }
}

pub(crate) fn drop_path(app: &Trial, path: &std::path::Path) {
    if let Some(path) = path.to_str() {
        apply(app, "file", 0, vec![path.into()], &Deleted::default());
    }
}

pub(super) fn attach(app: &Trial) {
    let weak = app.as_weak();
    let removed = Deleted::default();
    app.global::<NoteUI>().on_section(move |op, i| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        #[cfg(feature = "home-account")]
        if op == "pick" && app.global::<NoteUI>().get_unlocked() && !app.get_private_mode() {
            if let Some(paths) = rfd::FileDialog::new()
                .set_title("메모에 파일 경로 넣기")
                .pick_files()
            {
                apply(
                    &app,
                    "file",
                    0,
                    paths
                        .into_iter()
                        .filter_map(|p| p.to_str().map(String::from))
                        .collect(),
                    &removed,
                );
            }
            return;
        }
        apply(&app, &op, i, vec![], &removed);
    });
}
