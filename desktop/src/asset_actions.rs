//! Capture stable identities when the command opens. The picker holds no lease
//! while waiting for a user decision. Only Submit can start a catalog change.
use super::{home_notes::Editor, layout::Images, related, AssetActions, Trial};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel};
use std::{cell::RefCell, collections::HashSet, path::PathBuf, rc::Rc, sync::Arc, time::Duration};

#[cfg(feature = "home-account")]
mod classification;
pub(crate) mod editing;
mod management;
mod picker;
mod series;
#[cfg(feature = "home-account")]
mod tags;
pub(super) mod transfer;

type Targets = Vec<(String, String)>;

fn links(items: &Images, rows: ModelRc<i32>) -> Vec<String> {
    let mut seen = HashSet::new();
    rows.iter()
        .filter_map(|i| match items {
            Images::Sample(ids) => ids
                .get(i as usize)
                .filter(|&&id| id != 2)
                .map(|&id| format!("https://example.org/art/{}", related::sample_post(id) + 1)),
            Images::Catalog(items) => items
                .read()
                .unwrap()
                .get(i as usize)
                .map(|r| r.source.clone()),
        })
        .filter(|url| !url.is_empty() && seen.insert(url.clone()))
        .collect()
}

pub fn bind(app: &Trial, items: Images) {
    crate::viewer_actions::bind(app, items.clone());
    let ui = app.global::<AssetActions>();
    ui.set_gone(Default::default());
    let source = items.clone();
    ui.on_asset_id(move |i| match &source {
        Images::Sample(_) => SharedString::default(),
        Images::Catalog(items) => items
            .read()
            .unwrap()
            .get(i as usize)
            .map(|r| r.id.as_str())
            .unwrap_or_default()
            .into(),
    });
    let source = items.clone();
    ui.on_source_count(move |rows| links(&source, rows).len() as i32);
    ui.on_links(move |rows| links(&items, rows).join("\n").into());
    ui.on_all_liked(|rows, likes| {
        rows.iter()
            .all(|i| likes.row_data(i as usize) == Some(true))
    });
}

#[derive(Default)]
struct Picker {
    undoing: bool,
    dropped: bool,
    generation: u64,
    session: i32,
    ids: Vec<String>,
    album: String,
    entries: Targets,
    visible: Vec<usize>,
    chosen: Vec<usize>,
    new_album: Option<String>,
    artist: Option<String>,
    characters: picker::Characters,
}

impl Picker {
    fn filter(&mut self, ui: &AssetActions, query: &str) {
        if ui.get_characters() {
            self.filter_characters(ui, query);
            return;
        }
        let q = query.trim().to_lowercase();
        if ui.get_op() == "folder-move" {
            self.chosen.clear();
        }
        self.new_album = None;
        self.artist = None;
        ui.set_can_create_album(
            ui.get_op() == "album-add"
                && !q.is_empty()
                && !self
                    .entries
                    .iter()
                    .any(|(_, name)| name.to_lowercase() == q),
        );
        self.visible = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, (_, name))| {
                (q.is_empty() || name.to_lowercase().contains(&q)).then_some(i)
            })
            .collect();
        ui.set_names(ModelRc::new(VecModel::from(
            self.visible
                .iter()
                .map(|&i| SharedString::from(&self.entries[i].1))
                .collect::<Vec<_>>(),
        )));
        self.present(ui);
    }

    fn present(&self, ui: &AssetActions) {
        let mut checked = self
            .visible
            .iter()
            .map(|i| self.chosen.contains(i))
            .collect::<Vec<_>>();
        checked.push(self.artist.is_some());
        ui.set_checked(ModelRc::new(VecModel::from(checked)));
        ui.set_choice(if let Some(name) = &self.artist {
            format!("새 작가 · {name}").into()
        } else if let Some(&first) = self.chosen.first() {
            let label = &self.entries[first].1;
            if self.chosen.len() > 1 {
                format!("{}명 · {label}", self.chosen.len()).into()
            } else {
                label.as_str().into()
            }
        } else {
            SharedString::default()
        });
    }

    fn choose(&mut self, ui: &AssetActions, index: usize) {
        if ui.get_busy() {
            return;
        }
        let op = ui.get_op();
        ui.set_problem(Default::default());
        self.new_album = None;
        self.artist = None;
        if let Some(&i) = self.visible.get(index) {
            if ui.get_characters() {
                self.toggle_character(ui, i);
                return;
            }
            self.chosen = vec![i];
        } else if op == "album-add" && index == self.visible.len() && ui.get_can_create_album() {
            self.chosen.clear();
            self.new_album = Some(ui.get_query().trim().to_owned());
        } else if op == "artist" && !ui.get_query().trim().is_empty() {
            self.chosen.clear();
            self.artist = Some(ui.get_query().trim().to_owned());
        }
        self.present(ui);
    }

    fn target(&self, op: &mut String) -> Option<String> {
        if op == "album-add" && self.new_album.is_some() {
            *op = "album-new".into();
            return self.new_album.clone();
        }
        if op == "artist" && self.artist.is_some() {
            *op = "artist-new".into();
            return self.artist.clone();
        }
        match op.as_str() {
            "album-remove" => (!self.album.is_empty()).then(|| self.album.clone()),
            "album-add" | "folder-move" | "artist" => {
                self.chosen.first().map(|&i| self.entries[i].0.clone())
            }
            "like" | "unlike" | "trash" | "restore" => Some(String::new()),
            _ => None,
        }
    }
}

type Shared = Rc<RefCell<Picker>>;

/// The next position, in one direction, whose item is still in the page.
/// Runs past an end as -1 or `total`, like a plain step would.
fn kept(gone: &ModelRc<bool>, from: i32, step: i32, order: &ModelRc<i32>, total: i32) -> i32 {
    let mut at = from;
    while (0..total).contains(&at) {
        let row = order.row_data(at as usize).unwrap_or(at);
        if gone.row_data(row as usize) != Some(true) {
            break;
        }
        at += step.signum();
    }
    at
}

/// Mark items the viewer trashed (or got back). Returns the first page index changed.
fn mark_gone(app: &Trial, ids: &[String], value: bool) -> Option<i32> {
    let ui = app.global::<AssetActions>();
    let mut gone: Vec<_> = ui.get_gone().iter().collect();
    let total = app.get_total().max(0) as usize;
    gone.resize(total.max(gone.len()), false);
    let mut first = None;
    for (i, slot) in gone.iter_mut().enumerate() {
        if *slot != value
            && ids
                .iter()
                .any(|id| *id == ui.invoke_asset_id(i as i32).as_str())
        {
            *slot = value;
            first.get_or_insert(i as i32);
        }
    }
    ui.set_gone(ModelRc::new(VecModel::from(gone)));
    first
}

fn dismiss(app: &Trial, state: &Shared) {
    let ui = app.global::<AssetActions>();
    if ui.get_saving() {
        return;
    }
    let generation = state.borrow().generation + 1;
    state.replace(Picker {
        generation,
        ..Default::default()
    });
    ui.set_anchor_x(-1.);
    ui.set_anchor_y(-1.);
    ui.set_anchor_source(Default::default());
    ui.set_can_create_album(false);
    picker::reset(&ui);
    ui.set_op(Default::default());
    ui.set_busy(false);
    ui.set_names(Default::default());
    ui.set_checked(Default::default());
    ui.set_choice(Default::default());
    ui.set_problem(Default::default());
    ui.set_query(Default::default());
    app.invoke_finish_asset_command();
}

pub(crate) fn notify(app: &Trial, message: &str, undo: Vec<String>) {
    notice(app, message, undo, String::new());
}

fn notice(app: &Trial, message: &str, undo: Vec<String>, group_undo: String) {
    if app.get_private_mode() {
        return;
    }
    let ui = app.global::<AssetActions>();
    ui.set_batch_undo(false);
    ui.set_reject_undo(false);
    ui.set_destination(Default::default());
    ui.set_message(message.into());
    let weak = app.as_weak();
    let duration = if undo.is_empty()
        && group_undo.is_empty()
        && !message.contains("캐릭터 지정")
        && !message.contains("이동 완료")
        && !message.contains("추가 완료")
        && message != "추정 연결 해제"
    {
        2200
    } else {
        8000
    };
    ui.set_group_undo(group_undo.into());
    let ticket = ui.get_notice_id().wrapping_add(1);
    ui.set_notice_id(ticket);
    ui.set_undo_ids(ModelRc::new(VecModel::from(
        undo.into_iter().map(SharedString::from).collect::<Vec<_>>(),
    )));
    Timer::single_shot(Duration::from_millis(duration), move || {
        if let Some(app) = weak.upgrade() {
            let ui = app.global::<AssetActions>();
            if ui.get_notice_id() == ticket {
                ui.set_batch_undo(false);
                ui.set_undo_ids(Default::default());
                ui.set_group_undo(Default::default());
                ui.set_message(Default::default());
            }
        }
    });
}

pub(crate) struct Library {
    pub(crate) root: Option<PathBuf>,
    writer: Box<dyn Fn() -> Option<Arc<Editor>>>,
    // Tied to the notice, not to the current album or the selected rows.
    membership_undo: Rc<RefCell<Option<(i32, &'static str, String)>>>,
}

impl Library {
    fn membership_notice(
        app: &Trial,
        undo: &RefCell<Option<(i32, &'static str, String)>>,
        op: &str,
        target: String,
        ids: Vec<String>,
    ) {
        let (label, inverse) = match op {
            "like" => ("좋아요", "unlike"),
            "unlike" => ("좋아요 해제", "like"),
            "album-add" => ("앨범에 추가", "album-remove"),
            "album-remove" => ("앨범에서 제외", "album-add"),
            _ => return,
        };
        if ids.is_empty() {
            notify(app, "변경된 항목 없음", vec![]);
        } else if !app.get_private_mode() {
            notify(app, &format!("{}개 {label}", ids.len()), ids);
            *undo.borrow_mut() = Some((
                app.global::<AssetActions>().get_notice_id(),
                inverse,
                target,
            ));
        }
    }

    #[cfg(feature = "home-account")]
    pub(crate) fn has_writer(&self) -> bool {
        (self.writer)().is_some()
    }

    fn run(&self, app: &Trial, state: Shared, op: String, change: Option<(Vec<String>, String)>) {
        let ui = app.global::<AssetActions>();
        let saving = change.is_some();
        let undo = self.membership_undo.clone();
        ui.set_saving(saving);
        ui.set_busy(true);
        ui.set_problem(Default::default());
        let generation = state.borrow().generation;
        let weak = app.as_weak();
        let root = self.root.clone();
        let writer = (self.writer)();
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let result = execute(root, writer, &op, change);
            let _ = send.send((op, result));
        });
        slint::spawn_local(async move {
            let (op, result) = receive
                .await
                .unwrap_or_else(|_| (String::new(), Err("작업 실패")));
            if let Some(app) = weak.upgrade() {
                if state.borrow().generation != generation {
                    return;
                }
                let ui = app.global::<AssetActions>();
                ui.set_saving(false);
                ui.set_busy(false);
                match result {
                    Err(reason)
                        if state.borrow().undoing
                            || state.borrow().dropped
                            || matches!(
                                op.as_str(),
                                "like" | "unlike" | "trash" | "album-remove"
                            ) =>
                    {
                        dismiss(&app, &state);
                        notify(&app, reason, vec![]);
                    }
                    Err(reason) if !app.get_private_mode() => ui.set_problem(reason.into()),
                    Err(_) => dismiss(&app, &state),
                    Ok((entries, _, _)) if !saving => {
                        let mut p = state.borrow_mut();
                        p.entries = entries;
                        p.filter(&ui, &ui.get_query());
                    }
                    Ok((_, changed, target)) => {
                        let op = if op == "album-new" {
                            "album-add".to_owned()
                        } else {
                            op
                        };
                        let n = ui.get_count();
                        let undoing = state.borrow().undoing;
                        let ids = state.borrow().ids.clone();
                        let trashed = if op == "trash" {
                            ids.clone()
                        } else {
                            Vec::new()
                        };
                        dismiss(&app, &state);
                        app.set_folders_ready(false);
                        app.invoke_request_counts();
                        if app.get_current() >= 0 && matches!(op.as_str(), "trash" | "restore") {
                            // The page is reloaded when the viewer closes.
                            app.set_pending_refresh(true);
                            let changed = mark_gone(&app, &ids, op == "trash");
                            if op == "trash" {
                                app.invoke_pass_removed();
                            } else if let Some(i) = changed {
                                let place = app
                                    .get_viewing_marked()
                                    .then(|| app.get_marked_indices().iter().position(|n| n == i))
                                    .flatten();
                                app.invoke_go_to_position(place.map_or(i, |n| n as i32));
                            }
                        } else if app.get_current() >= 0 {
                            if undoing {
                                app.set_pending_refresh(true);
                            } else if matches!(op.as_str(), "like" | "unlike") {
                                if app.get_favorite()
                                    || app.get_sort_mode() == 2
                                    || app.get_post_mode()
                                {
                                    app.set_pending_refresh(true);
                                }
                                app.get_likes()
                                    .set_row_data(app.get_current() as usize, op == "like");
                                app.invoke_refresh_item(app.get_current());
                            }
                        } else if app.get_private_mode() {
                            app.set_pending_refresh(true);
                        } else {
                            app.invoke_reload_assets();
                        }
                        if undoing {
                            notify(&app, "되돌리기 완료", vec![]);
                            return;
                        }
                        if matches!(
                            op.as_str(),
                            "like" | "unlike" | "album-add" | "album-remove"
                        ) {
                            if n > 1 || op.starts_with("album-") {
                                Self::membership_notice(&app, &undo, &op, target, changed);
                            }
                            return;
                        }
                        let message = match op.as_str() {
                            "trash" => format!("에셋 {n}개 휴지통으로 이동 완료"),
                            "restore" => format!("에셋 {n}개 복원 완료"),
                            _ => format!("에셋 {n}개 적용 완료"),
                        };
                        notify(&app, &message, trashed);
                    }
                }
            }
        })
        .unwrap();
    }
}

#[cfg(feature = "home-account")]
fn execute(
    root: Option<PathBuf>,
    writer: Option<Arc<Editor>>,
    op: &str,
    change: Option<(Vec<String>, String)>,
) -> Result<(Targets, Vec<String>, String), &'static str> {
    let editor = editing::editor(root, writer)?;
    if let Some((ids, target)) = change {
        let (op, target) = if op == "album-new" {
            ("album-add", editor.inner.create_asset_album(&target)?)
        } else {
            (op, target)
        };
        if matches!(op, "like" | "unlike" | "album-add" | "album-remove") {
            return editor
                .inner
                .change_album_membership(op, &ids, &target)
                .map(|changed| (Vec::new(), changed, target));
        }
        editor.inner.manage_assets(op, &ids, &target)?;
        Ok((Vec::new(), Vec::new(), target))
    } else {
        editor
            .inner
            .asset_targets(op)
            .map(|rows| (rows, Vec::new(), String::new()))
    }
}

#[cfg(not(feature = "home-account"))]
fn execute(
    _: Option<PathBuf>,
    _: Option<Arc<Editor>>,
    _: &str,
    _: Option<(Vec<String>, String)>,
) -> Result<(Targets, Vec<String>, String), &'static str> {
    Err("읽기 전용")
}

pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    references: crate::gallery::References,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
    recognition: Rc<RefCell<Option<Arc<Editor>>>>,
) {
    let held = Rc::new(RefCell::new(None::<Arc<Editor>>));
    let fallback = held.clone();
    let active = recognition.clone();
    let writer = Rc::new(move || {
        writer()
            .or_else(|| fallback.borrow().clone())
            .or_else(|| active.borrow().clone())
    });
    let get = writer.clone();
    crate::release_hub::attach(app, root.clone(), move || get());
    #[cfg(feature = "home-account")]
    if let Some(directory) = root.clone() {
        let get = writer.clone();
        if app.get_allow_asset_edit() {
            crate::archive::attach(app, directory.clone(), writer.clone());
        }
        crate::pc_tools::attach(app, directory.clone(), writer.clone());
        crate::automation::attach(app, directory, move || get(), recognition.clone());
    }
    #[cfg(feature = "home-account")]
    if app.get_auto_assets() && app.get_allow_asset_edit() {
        let get = writer.clone();
        crate::background::attach(app, root.clone(), move || get(), recognition.clone());
    }
    let get = writer.clone();
    crate::organizer::attach(app, root.clone(), move || get(), recognition);
    let get = writer.clone();
    crate::discovery::attach(app, root.clone(), move || get());
    let get = writer.clone();
    crate::promotion::attach(app, root.clone(), move || get());
    let get = writer.clone();
    crate::home_discovery::attach(app, root.clone(), move || get());
    let weak = app.as_weak();
    app.global::<crate::Organizer>().on_discover(move |scope| {
        weak.unwrap()
            .global::<crate::Discovery>()
            .invoke_show(scope);
    });
    let weak = app.as_weak();
    app.global::<crate::Discovery>().on_updated(move || {
        weak.unwrap().global::<crate::Organizer>().invoke_updated();
    });
    let weak = app.as_weak();
    app.global::<crate::Organizer>().on_updated(move || {
        let app = weak.unwrap();
        if app.get_home_open() {
            app.invoke_home_action(crate::HomeAction::Refresh, Default::default(), 0);
        }
        app.set_folders_ready(false);
        app.invoke_request_counts();
        if app.get_private_mode() || app.get_loading() || app.get_current() >= 0 {
            app.set_pending_refresh(true);
        } else {
            app.invoke_reload_assets();
        }
    });
    let weak = app.as_weak();
    app.global::<crate::Organizer>().on_visit(move |id| {
        let app = weak.unwrap();
        if app.get_private_mode() || app.get_loading() {
            return;
        }
        if let Some(f) = app.get_folders().iter().find(|f| f.series && f.id == id) {
            app.global::<crate::Organizer>().invoke_close();
            app.set_organize_series(true);
            app.invoke_visit(2, id, f.name);
        }
    });
    let get = writer.clone();
    crate::library::similarity_review::attach(app, root.clone(), move || get());
    let get = writer.clone();
    crate::library::asset_trash::attach(app, root.clone(), move || get());
    let get = writer.clone();
    crate::recovery::attach(app, root.clone(), move || get(), held);
    let get = writer.clone();
    crate::viewer_actions::attach(app, root.clone(), move || get());
    let get = writer.clone();
    crate::artists::attach(app, root.clone(), move || get());
    let library = Rc::new(Library {
        membership_undo: Default::default(),
        root,
        writer: Box::new(move || writer()),
    });
    #[cfg(feature = "home-account")]
    {
        let get = library.clone();
        crate::performers::attach(app, library.root.clone(), move || (get.writer)());
        crate::work_editor::attach(app, library.clone());
        crate::home_picks::bind_likes(app, library.clone());
        crate::comics::bind_positions(app, library.clone());
        tags::attach(app, library.clone());
        if library.root.is_some() && app.global::<crate::Comics>().get_editable() {
            crate::comics::updates::attach(app, library.clone());
        }
        let edits = library.clone();
        let weak = app.as_weak();
        app.global::<crate::Comics>().on_persist(move |key, saved| {
            let app = weak.unwrap();
            let ui = app.global::<crate::Comics>();
            let Ok(id) = key.parse::<u64>() else {
                return;
            };
            if !ui.get_editable()
                || app.get_private_mode()
                || (!app.get_comics_open() && !ui.get_pick_reader())
            {
                return;
            }
            ui.set_saving(true);
            edits.catalog_write(
                &app,
                move |editor| {
                    editor
                        .inner
                        .catalog_bookmark(id, saved)
                        .map_err(|_| "북마크 저장 실패")
                },
                move |app, result| {
                    let ui = app.global::<crate::Comics>();
                    ui.set_saving(false);
                    if !app.get_private_mode() {
                        if result.is_ok() {
                            if app.get_pick_mode() == 0 {
                                let rows = app.get_manga_rows();
                                let id = format!("manga:kHentai:{key}");
                                if let Some((i, mut row)) =
                                    rows.iter().enumerate().find(|(_, r)| r.id == id.as_str())
                                {
                                    row.marked = saved;
                                    row.origin =
                                        match (row.origin.as_str().starts_with("주간 인기"), saved)
                                        {
                                            (true, true) => "주간 인기 · 북마크",
                                            (true, false) => "주간 인기",
                                            (false, true) => "북마크",
                                            (false, false) => "북마크 해제",
                                        }
                                        .into();
                                    rows.set_row_data(i, row);
                                }
                            }
                            if app.get_comics_open() || ui.get_pick_reader() {
                                ui.invoke_saved(key, saved);
                            }
                        } else {
                            ui.set_notice("북마크 저장 실패".into());
                        }
                    }
                },
            );
        });
    }
    bind_suggestions(app, library.clone());
    editing::attach(app, library.clone());
    management::attach(app, library.clone());
    series::attach(app, library.clone(), references);
    let weak = app.as_weak();
    app.global::<AssetActions>()
        .on_kept(move |from, step, order, total| {
            kept(
                &weak.unwrap().global::<AssetActions>().get_gone(),
                from,
                step,
                &order,
                total,
            )
        });
    let state = Shared::default();
    transfer::attach(app, library.clone(), state.clone());
    picker::attach(app, state.clone(), library.clone());
    #[cfg(feature = "home-account")]
    classification::attach(app, library.clone());
    let ui = app.global::<AssetActions>();
    let (weak, p) = (app.as_weak(), state.clone());
    ui.on_cancel(move || dismiss(&weak.unwrap(), &p));
    let (weak, p) = (app.as_weak(), state.clone());
    ui.on_filter(move |q| {
        p.borrow_mut()
            .filter(&weak.unwrap().global::<AssetActions>(), &q)
    });
    let (weak, p) = (app.as_weak(), state.clone());
    ui.on_choose(move |i| {
        p.borrow_mut()
            .choose(&weak.unwrap().global::<AssetActions>(), i as usize)
    });
    let (weak, p, db) = (app.as_weak(), state.clone(), library.clone());
    ui.on_begin(move |op, rows| {
        let app = weak.unwrap();
        let ui = app.global::<AssetActions>();
        if app.get_private_mode()
            || app.get_loading()
            || !ui.get_op().is_empty()
            || rows.row_count() == 0
        {
            return;
        }
        if picker::handles(&op) {
            let current = app.global::<crate::SeriesHub>().get_current();
            let source = if op == "character-correct" || op == "character-remove" {
                current.id
            } else {
                SharedString::default()
            };
            ui.invoke_character_source(op, rows, source);
            return;
        }
        if op == "copy" {
            let urls = ui.invoke_links(rows);
            notify(
                &app,
                if !urls.is_empty() && ui.invoke_copy(urls) {
                    "출처 복사 완료"
                } else {
                    "출처 복사 실패"
                },
                Vec::new(),
            );
            return;
        }
        if !app.get_allow_asset_edit() {
            notify(&app, "읽기 전용", Vec::new());
            return;
        }
        let ids = rows
            .iter()
            .map(|i| ui.invoke_asset_id(i).to_string())
            .collect::<Vec<_>>();
        if ids.iter().any(String::is_empty) {
            return;
        }
        app.invoke_cancel_peek();
        ui.set_undo_ids(Default::default());
        ui.set_group_undo(Default::default());
        ui.set_message(Default::default());
        ui.set_count(ids.len() as i32);
        let generation = p.borrow().generation + 1;
        p.replace(Picker {
            generation,
            session: app.get_session(),
            ids,
            album: app.get_group_id().to_string(),
            ..Default::default()
        });
        ui.set_op(op.clone());
        if matches!(op.as_str(), "like" | "unlike" | "trash" | "album-remove") {
            ui.invoke_submit();
        } else if ui.get_picking() {
            db.run(&app, p.clone(), op.to_string(), None);
        }
    });
    let (weak, p, db) = (app.as_weak(), state.clone(), library.clone());
    ui.on_undo(move || {
        let app = weak.unwrap();
        let ui = app.global::<AssetActions>();
        if app.get_private_mode()
            || !app.get_allow_asset_edit()
            || app.get_loading()
            || (app.get_current() >= 0 && ui.get_undo_ids().row_count() == 0)
            || !ui.get_op().is_empty()
        {
            return;
        }
        if !ui.get_group_undo().is_empty() {
            let series = app.global::<crate::SeriesHub>();
            if series.get_editable()
                && !series.get_saving()
                && !app.get_series_loading()
                && series.get_dialog().is_empty()
            {
                series.invoke_submit("group-undo".into(), Default::default(), ui.get_group_undo());
                if series.get_saving() {
                    ui.set_message(Default::default());
                    ui.set_group_undo(Default::default());
                }
            }
            return;
        }
        let ids = ui
            .get_undo_ids()
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>();
        if ids.is_empty() {
            return;
        }
        let generation = p.borrow().generation + 1;
        ui.set_count(ids.len() as i32);
        let inverse = db
            .membership_undo
            .borrow_mut()
            .take()
            .filter(|(ticket, _, _)| *ticket == ui.get_notice_id());
        ui.set_undo_ids(Default::default());
        ui.set_message(Default::default());
        if let Some((_, op, target)) = inverse {
            p.replace(Picker {
                generation,
                session: app.get_session(),
                undoing: true,
                ..Default::default()
            });
            ui.set_op(op.into());
            db.run(&app, p.clone(), op.to_owned(), Some((ids, target)));
            return;
        }
        p.replace(Picker {
            generation,
            session: app.get_session(),
            ids,
            ..Default::default()
        });
        ui.set_op("restore".into());
        ui.invoke_submit();
    });
    let weak = app.as_weak();
    ui.on_submit(move || {
        let app = weak.unwrap();
        let ui = app.global::<AssetActions>();
        let p = state.borrow();
        if !app.get_allow_asset_edit()
            || app.get_private_mode()
            || app.get_loading()
            || ui.get_busy()
            || p.ids.is_empty()
        {
            return;
        }
        if p.session != app.get_session() {
            ui.set_problem("목록 변경 · 다시 선택 필요".into());
            return;
        }
        if ui.get_characters() {
            drop(p);
            picker::submit(&app, &library, state.clone());
            return;
        }
        let mut op = ui.get_op().to_string();
        if let Some(target) = p.target(&mut op) {
            library.run(&app, state.clone(), op, Some((p.ids.clone(), target)));
        }
    });
}

fn bind_suggestions(app: &Trial, db: Rc<Library>) {
    let weak = app.as_weak();
    app.global::<crate::InspectorData>()
        .on_resolve(move |assign| {
            let app = weak.unwrap();
            let dock = app.global::<crate::InspectorData>();
            let i = app.get_facts_index();
            let artist = app.get_facts().candidate_id.to_string();
            if !app.get_allow_asset_edit()
                || app.get_private_mode()
                || app.get_loading()
                || i < 0
                || i != app.get_facts_owner()
                || artist.is_empty()
                || dock.get_busy()
            {
                return;
            }
            let id = app.global::<AssetActions>().invoke_asset_id(i).to_string();
            if id.is_empty() {
                return;
            }
            dock.set_busy(true);
            let session = app.get_session();
            db.write::<()>(
                &app,
                move |editor| {
                    #[cfg(feature = "home-account")]
                    if assign {
                        editor.inner.manage_assets("artist", &[id], &artist)
                    } else {
                        editor
                            .inner
                            .edit_artist("dismiss-style", &id, &artist)
                            .map(|_| ())
                    }
                    #[cfg(not(feature = "home-account"))]
                    {
                        let _ = (editor, id, artist);
                        Err("읽기 전용")
                    }
                },
                move |app, result| {
                    app.global::<crate::InspectorData>().set_busy(false);
                    if let Err(reason) = result {
                        notify(&app, reason, Vec::new());
                        return;
                    }
                    if app.get_session() == session && app.get_facts_index() == i {
                        app.invoke_read_facts(i);
                    }
                    if assign || app.get_group_id().starts_with("style:") {
                        app.invoke_request_counts();
                        if app.get_area() == 1 {
                            if app.get_current() >= 0 {
                                app.set_pending_refresh(true);
                            } else {
                                app.invoke_reload_assets();
                            }
                        }
                    }
                    notify(
                        &app,
                        if assign {
                            "작가 지정 완료"
                        } else {
                            "추천에서 제외 완료"
                        },
                        Vec::new(),
                    );
                },
            );
        });
}
