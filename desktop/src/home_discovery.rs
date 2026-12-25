//! Home screen "새로 발견한 캐릭터" 5+ image suggestions across all 기타 buckets.
use crate::{home_notes::Editor, HomeDiscovery, HomeDiscoveryItem, LinkChoice, Promotion, Trial};
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, ModelRc, SharedString, VecModel};
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

#[derive(Clone)]
struct Entry {
    series_id: String,
    series_name: String,
    extras_target_id: String,
    group_name: Option<String>,
    tag: String,
    image_count: usize,
    asset_ids: Vec<String>,
}

struct State {
    root: Option<PathBuf>,
    writer: Box<dyn Fn() -> Option<Arc<Editor>>>,
    entries: RefCell<Vec<Entry>>,
    version: Cell<u64>,
}

fn allowed(app: &Trial) -> bool {
    app.get_allow_asset_edit() && !app.get_private_mode() && !app.get_safe_only()
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

#[cfg(feature = "home-account")]
fn thumb(root: &Path, id: &str) -> Option<slint::SharedPixelBuffer<slint::Rgb8Pixel>> {
    let item = crate::library::refresh(root, id).ok()??;
    let rgb = image::load_from_memory(&item.bytes(false).ok()?)
        .ok()?
        .thumbnail(140, 180)
        .into_rgb8();
    Some(slint::SharedPixelBuffer::clone_from_slice(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
    ))
}

impl State {
    fn clear(&self, app: &Trial) {
        self.version.set(self.version.get() + 1);
        self.entries.borrow_mut().clear();
        let ui = app.global::<HomeDiscovery>();
        ui.set_items(Default::default());
        ui.set_dialog_open(false);
        ui.set_linking(false);
        ui.set_selected_index(-1);
        ui.set_busy(false);
        ui.set_problem(Default::default());
        ui.set_choices(Default::default());
    }

    fn refresh(self: &Rc<Self>, app: &Trial) {
        if !allowed(app) {
            self.clear(app);
            return;
        }
        let ui = app.global::<HomeDiscovery>();
        if ui.get_busy() || ui.get_linking() {
            return;
        }
        let Some(root) = self.root.clone() else {
            self.clear(app);
            return;
        };
        let version = self.version.get() + 1;
        self.version.set(version);
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            #[cfg(feature = "home-account")]
            let rows = {
                let Some((reader, _guards)) = crate::library::account_connection(&root) else {
                    return;
                };
                app_lib::library::MemoEditor::home_extras_suggestions(&reader)
                    .into_iter()
                    .map(|item| {
                        let cover = thumb(&root, &item.cover_asset_id);
                        let entry = Entry {
                            series_id: item.series_id,
                            series_name: item.series_name,
                            extras_target_id: item.extras_target_id,
                            group_name: item.group_name,
                            tag: item.tag,
                            image_count: item.image_count,
                            asset_ids: item.asset_ids,
                        };
                        (entry, cover)
                    })
                    .collect::<Vec<_>>()
            };
            #[cfg(not(feature = "home-account"))]
            let rows = {
                let _ = root;
                Vec::<(Entry, Option<slint::SharedPixelBuffer<slint::Rgb8Pixel>>)>::new()
            };
            let _ = send.send(rows);
        });
        let (weak, owner) = (app.as_weak(), self.clone());
        slint::spawn_local(async move {
            let Ok(rows) = receive.await else {
                return;
            };
            let Some(app) = weak.upgrade() else {
                return;
            };
            if owner.version.get() != version
                || !allowed(&app)
                || app.global::<HomeDiscovery>().get_linking()
                || app.global::<HomeDiscovery>().get_busy()
            {
                return;
            }
            let mut entries = Vec::with_capacity(rows.len());
            let mut items = Vec::with_capacity(rows.len());
            for (entry, cover) in rows {
                let (name, sure) = crate::promotion::tag_name(&entry.tag);
                let location = match &entry.group_name {
                    Some(group) if !group.is_empty() => {
                        format!("{} · {} 기타", entry.series_name, group)
                    }
                    _ => format!("{} · 기타", entry.series_name),
                };
                items.push(HomeDiscoveryItem {
                    name: name.into(),
                    uncertain: !sure,
                    location: location.into(),
                    count: entry.image_count as i32,
                    cover: cover.map(Image::from_rgb8).unwrap_or_default(),
                });
                entries.push(entry);
            }
            let empty = entries.is_empty();
            owner.entries.replace(entries);
            let ui = app.global::<HomeDiscovery>();
            ui.set_items(model(items));
            if empty && ui.get_dialog_open() {
                ui.set_dialog_open(false);
                ui.set_linking(false);
                ui.set_selected_index(-1);
                ui.set_choices(Default::default());
            }
        })
        .unwrap();
    }

    fn register(self: &Rc<Self>, app: &Trial, index: i32) {
        if !allowed(app) || index < 0 {
            return;
        }
        let ui = app.global::<HomeDiscovery>();
        if ui.get_busy() {
            return;
        }
        let Some(entry) = self.entries.borrow().get(index as usize).cloned() else {
            return;
        };
        let ids = entry.asset_ids;
        if ids.is_empty() {
            return;
        }
        ui.set_dialog_open(false);
        ui.set_linking(false);
        ui.set_selected_index(-1);
        ui.set_problem(Default::default());
        app.global::<Promotion>().invoke_show(
            entry.series_id.into(),
            entry.extras_target_id.into(),
            model(ids.into_iter().map(SharedString::from).collect()),
            entry.tag.into(),
        );
    }

    fn start_link(self: &Rc<Self>, app: &Trial, index: i32) {
        if !allowed(app) || index < 0 {
            return;
        }
        let ui = app.global::<HomeDiscovery>();
        if ui.get_busy() {
            return;
        }
        let Some(entry) = self.entries.borrow().get(index as usize).cloned() else {
            return;
        };
        let Some(root) = self.root.clone() else {
            return;
        };
        ui.set_selected_index(index);
        ui.set_linking(true);
        ui.set_dialog_open(true);
        ui.set_busy(true);
        ui.set_problem(Default::default());
        ui.set_choices(Default::default());
        let version = self.version.get();
        let (series_id, group) = (entry.series_id, entry.group_name);
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            #[cfg(feature = "home-account")]
            let list = crate::library::account_connection(&root)
                .map(|(reader, _guards)| {
                    let groups =
                        crate::organizer::target_groups(&reader, &series_id).unwrap_or_default();
                    let mut rows =
                        app_lib::library::MemoEditor::series_characters(&reader, &series_id)
                            .into_iter()
                            .map(|(id, name)| {
                                let group = groups.get(&id).map_or("", |g| &g.1).to_owned();
                                (id, name, group)
                            })
                            .collect::<Vec<_>>();
                    // A find from one group's 기타 most likely belongs to that group.
                    if let Some(group) = group.filter(|g| !g.is_empty()) {
                        rows.sort_by_key(|row| row.2 != group);
                    }
                    rows
                })
                .unwrap_or_default();
            #[cfg(not(feature = "home-account"))]
            let list = {
                let _ = (root, series_id, group);
                Vec::<(String, String, String)>::new()
            };
            let _ = send.send(list);
        });
        let (weak, owner) = (app.as_weak(), self.clone());
        slint::spawn_local(async move {
            let list = receive.await.unwrap_or_default();
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<HomeDiscovery>();
            ui.set_busy(false);
            if owner.version.get() != version || !allowed(&app) || !ui.get_linking() {
                return;
            }
            let choices = list
                .into_iter()
                .map(|(id, name, group)| LinkChoice {
                    id: id.into(),
                    name: name.into(),
                    group: group.into(),
                })
                .collect();
            ui.set_choices(model(choices));
        })
        .unwrap();
    }

    fn run_action(
        self: &Rc<Self>,
        app: &Trial,
        op: &'static str,
        data: Value,
        notify_counts: bool,
    ) {
        let ui = app.global::<HomeDiscovery>();
        if !allowed(app) || ui.get_busy() {
            return;
        }
        ui.set_busy(true);
        ui.set_problem(Default::default());
        let (root, writer) = (self.root.clone(), (self.writer)());
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            #[cfg(feature = "home-account")]
            let result = crate::asset_actions::editing::editor(root, writer)
                .and_then(|editor| editor.inner.character_action(op, &data));
            #[cfg(not(feature = "home-account"))]
            let result = {
                let _ = (root, writer, data);
                Err::<Value, _>("읽기 전용")
            };
            let _ = send.send(result);
        });
        let (weak, owner) = (app.as_weak(), self.clone());
        slint::spawn_local(async move {
            let result = receive.await.unwrap_or(Err("처리 실패"));
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<HomeDiscovery>();
            ui.set_busy(false);
            match result {
                Ok(_) => {
                    ui.set_linking(false);
                    ui.set_selected_index(-1);
                    ui.set_choices(Default::default());
                    if notify_counts {
                        app.set_folders_ready(false);
                        app.set_pending_refresh(true);
                        app.invoke_request_counts();
                    }
                    owner.refresh(&app);
                }
                Err(problem) => {
                    ui.set_problem(problem.into());
                }
            }
        })
        .unwrap();
    }

    fn confirm_link(self: &Rc<Self>, app: &Trial, target_id: String) {
        let ui = app.global::<HomeDiscovery>();
        let index = ui.get_selected_index();
        if index < 0 || target_id.is_empty() {
            return;
        }
        let Some(entry) = self.entries.borrow().get(index as usize).cloned() else {
            return;
        };
        let data = json!({
            "extrasTargetId": entry.extras_target_id,
            "characterTargetId": target_id,
            "tag": (!entry.tag.is_empty()).then_some(&entry.tag),
            "assetIds": entry.asset_ids,
        });
        self.run_action(app, "link-suggestion", data, true);
    }

    fn ignore(self: &Rc<Self>, app: &Trial, index: i32) {
        if index < 0 {
            return;
        }
        let Some(entry) = self.entries.borrow().get(index as usize).cloned() else {
            return;
        };
        if entry.tag.is_empty() {
            return;
        }
        self.run_action(app, "ignore-suggestion", json!({"tag": entry.tag}), false);
    }
}

pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
) {
    let owner = Rc::new(State {
        root,
        writer: Box::new(writer),
        entries: Default::default(),
        version: Default::default(),
    });
    let ui = app.global::<HomeDiscovery>();
    let (weak, st) = (app.as_weak(), owner.clone());
    ui.on_refresh(move || st.refresh(&weak.unwrap()));
    let weak = app.as_weak();
    ui.on_open_all(move || {
        let app = weak.unwrap();
        let ui = app.global::<HomeDiscovery>();
        ui.set_linking(false);
        ui.set_selected_index(-1);
        ui.set_problem(Default::default());
        ui.set_dialog_open(true);
    });
    let (weak, st) = (app.as_weak(), owner.clone());
    ui.on_register(move |i| st.register(&weak.unwrap(), i));
    let (weak, st) = (app.as_weak(), owner.clone());
    ui.on_start_link(move |i| st.start_link(&weak.unwrap(), i));
    let (weak, st) = (app.as_weak(), owner.clone());
    ui.on_confirm_link(move |id| st.confirm_link(&weak.unwrap(), id.to_string()));
    let weak = app.as_weak();
    ui.on_cancel_link(move || {
        let app = weak.unwrap();
        let ui = app.global::<HomeDiscovery>();
        ui.set_linking(false);
        ui.set_selected_index(-1);
        ui.set_problem(Default::default());
        ui.set_choices(Default::default());
    });
    let (weak, st) = (app.as_weak(), owner.clone());
    ui.on_ignore(move |i| st.ignore(&weak.unwrap(), i));
    ui.on_matching(|rows, query| {
        use slint::Model;
        model(crate::find::name_hits(rows.iter().map(|r| r.name), &query))
    });
    let weak = app.as_weak();
    ui.on_close(move || {
        let app = weak.unwrap();
        let ui = app.global::<HomeDiscovery>();
        if ui.get_busy() {
            return;
        }
        ui.set_dialog_open(false);
        ui.set_linking(false);
        ui.set_selected_index(-1);
        ui.set_problem(Default::default());
        ui.set_choices(Default::default());
    });
    if app.get_home_open() {
        owner.refresh(app);
    }
}
