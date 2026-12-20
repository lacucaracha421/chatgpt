//! Asset trash. Read a consistent page through the guarded catalog, then acquire
//! the desktop editor only for an explicit user action.
use super::{item_columns, local_root, media_scope, open, read_item, Item};
use crate::{home_notes::Editor, layout::Images, loader, TrashHub, TrashItem, Trial};
use chrono::{DateTime, Duration, Local};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

const PAGE: usize = 100;
const FAILED: &str = "휴지통을 불러오지 못했어요.";
const TRASH:&str="asset.status='trash' AND NOT EXISTS (SELECT 1 FROM asset_purge_pending p WHERE p.asset_id=asset.id)";

struct Entry {
    id: String,
    name: String,
    timestamp: String,
    preview: Option<Item>,
}
struct Page {
    total: i32,
    bytes: u64,
    retention: i32,
    token: String,
    rows: Vec<Entry>,
}

fn read(root: &Path, safe: bool, limit: usize) -> Result<Page, &'static str> {
    let root = local_root(root).map_err(|_| FAILED)?;
    let (mut db, _guards) = open(&root).map_err(|_| FAILED)?;
    let tx = db.transaction().map_err(|_| FAILED)?;
    // Missing media must remain restorable. Only build a preview when the
    // canonical path and format checks used by the gallery succeed.
    let eligible = media_scope(true, safe).replace("asset.status='normal'", "asset.status='trash'");
    let scope = if safe {
        format!("{TRASH} AND ({eligible})")
    } else {
        TRASH.to_owned()
    };
    let (total, bytes, retention) = tx
        .query_row(
            &format!(
                "SELECT count(*),coalesce(sum(asset.byte_size),0),
         (SELECT coalesce(trash_retention_days,0) FROM library_settings WHERE singleton=1)
         FROM assets asset WHERE {scope}"
            ),
            [],
            |r| Ok((r.get(0)?, r.get::<_, i64>(1)?.max(0) as u64, r.get(2)?)),
        )
        .map_err(|_| FAILED)?;
    #[cfg(feature = "home-account")]
    let token = if safe || total == 0 {
        String::new()
    } else {
        app_lib::library::MemoEditor::trash_token(&tx)?
    };
    #[cfg(not(feature = "home-account"))]
    let token = String::new();
    let mut query = tx
        .prepare(&format!(
            "SELECT {},asset.trashed_at,coalesce(({eligible}),0)
         FROM assets asset WHERE {scope}
         ORDER BY asset.trashed_at DESC,asset.id DESC LIMIT ?1",
            item_columns()
        ))
        .map_err(|_| FAILED)?;
    let rows = query
        .query_map([limit as i64], |r| {
            let preview = if r.get::<_, bool>(21)? {
                read_item(&root, r).ok()
            } else {
                None
            };
            Ok(Entry {
                id: r.get(4)?,
                name: r.get(3)?,
                timestamp: r.get(20)?,
                preview,
            })
        })
        .map_err(|_| FAILED)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|_| FAILED)?;
    Ok(Page {
        total,
        bytes,
        retention,
        token,
        rows,
    })
}

fn bytes(n: u64) -> String {
    let mut amount = n as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if amount < 1024. || unit == "TB" {
            return if unit == "B" {
                format!("{n} B")
            } else {
                format!("{amount:.1} {unit}")
            };
        }
        amount /= 1024.;
    }
    unreachable!()
}

fn dates(timestamp: &str, days: i32) -> (String, String, bool) {
    let Ok(when) = DateTime::parse_from_rfc3339(timestamp) else {
        return ("—".into(), "날짜 확인 필요".into(), false);
    };
    let date = when.with_timezone(&Local).format("%Y.%m.%d").to_string();
    if days == 0 {
        return (date, "자동 삭제 안 함".into(), false);
    }
    let due = when + Duration::days(i64::from(days));
    let left = (due.with_timezone(&Local).date_naive() - Local::now().date_naive()).num_days();
    if left > 0 {
        (date, format!("{left}일 후 영구 삭제"), false)
    } else {
        (date, "곧 영구 삭제".into(), true)
    }
}

enum Edit {
    Restore(Vec<String>),
    Policy(u32),
    Empty(String),
}

#[cfg(feature = "home-account")]
fn edit(
    root: Option<PathBuf>,
    writer: Option<Arc<Editor>>,
    op: Edit,
) -> Result<String, &'static str> {
    let e = crate::asset_actions::editing::editor(root, writer)?;
    Ok(match op {
        Edit::Restore(ids) => {
            e.inner.restore_trash(&ids)?;
            format!("에셋 {}개를 복원했어요.", ids.len())
        }
        Edit::Policy(days) => {
            e.inner.save_trash_retention((days > 0).then_some(days))?;
            "보존 설정을 저장했어요.".into()
        }
        Edit::Empty(token) => {
            let summary = e.inner.empty_confirmed_trash(&token)?;
            let failed = summary.failed_asset_ids.len();
            if failed > 0 {
                format!("{}개 삭제, {failed}개 삭제 실패", summary.deleted_count)
            } else {
                format!("에셋 {}개를 영구 삭제했어요.", summary.deleted_count)
            }
        }
    })
}

struct State {
    root: Option<PathBuf>,
    writer: Box<dyn Fn() -> Option<Arc<Editor>>>,
    open: Cell<bool>,
    safe: Cell<bool>,
    version: Cell<usize>,
    page: RefCell<Option<Page>>,
    window: Arc<AtomicUsize>,
}

impl State {
    fn valid(&self, app: &Trial) -> bool {
        self.open.get() && !app.get_private_mode() && self.safe.get() == app.get_safe_only()
    }
    fn reset(&self, app: &Trial) {
        let ui = app.global::<TrashHub>();
        self.version.set(self.version.get() + 1);
        self.window.fetch_add(1, Ordering::Relaxed);
        self.open.set(false);
        self.page.take();
        ui.set_policy(false);
        ui.set_confirm(false);
        ui.set_loading(false);
        ui.set_items(Default::default());
        ui.set_problem(Default::default());
        ui.set_message(Default::default());
        ui.set_selected(0);
        ui.set_has_more(false);
        ui.set_editable(false);
        ui.set_unfiltered(false);
    }

    fn load(self: &Rc<Self>, app: &Trial, limit: usize) {
        let ui = app.global::<TrashHub>();
        if !self.valid(app) || ui.get_busy() || ui.get_loading() {
            return;
        }
        let Some(root) = self.root.clone() else {
            ui.set_total(0);
            return;
        };
        let safe = self.safe.get();
        let version = self.version.get();
        ui.set_problem(Default::default());
        ui.set_loading(true);
        ui.set_confirm(false);
        let (send, recv) = futures_channel::oneshot::channel();
        let state = self.clone();
        let weak = app.as_weak();
        std::thread::spawn(move || {
            let _ = send.send(read(&root, safe, limit));
        });
        slint::spawn_local(async move {
            let result = recv.await.unwrap_or(Err(FAILED));
            let Some(app) = weak.upgrade() else { return };
            if !state.valid(&app) || version != state.version.get() {
                return;
            }
            let ui = app.global::<TrashHub>();
            ui.set_loading(false);
            let data = match result {
                Ok(page) => page,
                Err(reason) => {
                    ui.set_problem(reason.into());
                    ui.set_editable(false);
                    return;
                }
            };
            state.window.fetch_add(1, Ordering::Relaxed);
            let previous: HashMap<_, _> = ui
                .get_items()
                .iter()
                .map(|r| (r.id.to_string(), r))
                .collect();
            let cards = data
                .rows
                .iter()
                .map(|item| {
                    let (date, expiry, urgent) = dates(&item.timestamp, data.retention);
                    let old = previous.get(&item.id);
                    TrashItem {
                        id: item.id.as_str().into(),
                        name: item.name.as_str().into(),
                        date: date.into(),
                        expiry: expiry.into(),
                        urgent,
                        checked: old.is_some_and(|r| r.checked),
                        cover: old.map(|r| r.cover.clone()).unwrap_or_default(),
                    }
                })
                .collect::<Vec<_>>();
            ui.set_total(data.total);
            ui.set_size(bytes(data.bytes).into());
            ui.set_retention(data.retention);
            ui.set_draft(data.retention.to_string().into());
            ui.set_editable(app.get_allow_asset_edit());
            ui.set_unfiltered(!safe);
            ui.set_has_more(cards.len() < data.total as usize);
            ui.set_selected(cards.iter().filter(|i| i.checked).count() as i32);
            state.page.replace(Some(data));
            ui.set_items(ModelRc::new(VecModel::from(cards)));
            ui.set_revision(ui.get_revision().wrapping_add(1));
        })
        .unwrap();
    }

    fn change(self: &Rc<Self>, app: &Trial, op: Edit) {
        let ui = app.global::<TrashHub>();
        if !self.valid(app)
            || !ui.get_editable()
            || !app.get_allow_asset_edit()
            || ui.get_loading()
            || ui.get_busy()
        {
            return;
        }
        if self.safe.get() && !matches!(&op, Edit::Restore(_)) {
            return;
        }
        if matches!(&op, Edit::Empty(_)) != ui.get_confirm() {
            return;
        }
        if let Edit::Restore(ids) = &op {
            if ids.is_empty() {
                return;
            }
        }
        let root = self.root.clone();
        let writer = (self.writer)();
        ui.set_busy(true);
        ui.set_message(Default::default());
        ui.set_problem(Default::default());
        let (send, recv) = futures_channel::oneshot::channel();
        let state = self.clone();
        let weak = app.as_weak();
        std::thread::spawn(move || {
            #[cfg(feature = "home-account")]
            let result = edit(root, writer, op);
            #[cfg(not(feature = "home-account"))]
            let result: Result<String, &'static str> = {
                let _ = (root, writer, op);
                Err("읽기 전용이에요.")
            };
            let _ = send.send(result);
        });
        slint::spawn_local(async move {
            let result = recv
                .await
                .unwrap_or(Err("휴지통 변경을 완료하지 못했어요."));
            let Some(app) = weak.upgrade() else { return };
            let ui = app.global::<TrashHub>();
            ui.set_busy(false);
            ui.set_confirm(false);
            ui.set_policy(false);
            if result.is_ok() {
                ui.invoke_updated();
            }
            if !state.valid(&app) {
                return;
            }
            let message = match result {
                Ok(s) => s,
                Err(reason) => reason.to_owned(),
            };
            ui.set_message(message.into());
            state.load(&app, ui.get_items().row_count().max(PAGE));
        })
        .unwrap();
    }

    fn visible(&self, app: &Trial, start: i32, end: i32) {
        let Some(data) = self.page.borrow().as_ref().map(|page| {
            let model = app.global::<TrashHub>().get_items();
            let mut work = Vec::new();
            for (i, mut row) in model.iter().enumerate() {
                if (start..end).contains(&(i as i32)) {
                    if row.cover.size().width == 0 {
                        if let Some(item) =
                            page.rows.get(i).and_then(|entry| entry.preview.as_ref())
                        {
                            work.push((i, item.clone()));
                        }
                    }
                } else if row.cover.size().width > 0 {
                    row.cover = Image::default();
                    model.set_row_data(i, row);
                }
            }
            work
        }) else {
            return;
        };
        let window = self.window.clone();
        let version = window.fetch_add(1, Ordering::Relaxed) + 1;
        if data.is_empty() {
            return;
        }
        let weak = app.as_weak();
        let safe = self.safe.get();
        std::thread::spawn(move || {
            for (i, item) in data {
                if window.load(Ordering::Relaxed) != version {
                    break;
                }
                let Ok(buffer) = loader::decode(None, &Images::catalog(vec![item]), 0, false)
                else {
                    continue;
                };
                let current = window.clone();
                if weak
                    .upgrade_in_event_loop(move |app| {
                        if app.get_private_mode()
                            || app.get_safe_only() != safe
                            || current.load(Ordering::Relaxed) != version
                        {
                            return;
                        }
                        let model = app.global::<TrashHub>().get_items();
                        if let Some(mut row) = model.row_data(i) {
                            row.cover = Image::from_rgb8(buffer);
                            model.set_row_data(i, row);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
    }
}

pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
) {
    let state = Rc::new(State {
        root,
        writer: Box::new(writer),
        open: Cell::new(false),
        safe: Cell::new(false),
        version: Cell::new(0),
        page: RefCell::new(None),
        window: Default::default(),
    });
    let ui = app.global::<TrashHub>();
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_open(move || {
        let app = weak.unwrap();
        s.reset(&app);
        if app.get_private_mode() {
            return;
        }
        s.open.set(true);
        s.safe.set(app.get_safe_only());
        s.load(&app, PAGE);
    });
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_close(move || s.reset(&weak.unwrap()));
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_more(move || {
        let app = weak.unwrap();
        s.load(
            &app,
            app.global::<TrashHub>().get_items().row_count() + PAGE,
        );
    });
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_visible_range(move |start, end| {
        let app = weak.unwrap();
        if s.valid(&app) {
            s.visible(&app, start, end);
        }
    });
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_toggle(move |index| {
        let app = weak.unwrap();
        let ui = app.global::<TrashHub>();
        if !s.valid(&app) || ui.get_busy() || ui.get_confirm() || !ui.get_editable() {
            return;
        }
        let items = ui.get_items();
        let mut count = ui.get_selected();
        if index < 0 {
            let value = count as usize != items.row_count();
            for (i, mut row) in items.iter().enumerate() {
                row.checked = value;
                items.set_row_data(i, row);
            }
            count = if value { items.row_count() as i32 } else { 0 };
        } else if let Some(mut row) = items.row_data(index as usize) {
            row.checked = !row.checked;
            count += if row.checked { 1 } else { -1 };
            items.set_row_data(index as usize, row);
        }
        ui.set_selected(count);
    });
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_restore(move |index| {
        let app = weak.unwrap();
        let ids = app
            .global::<TrashHub>()
            .get_items()
            .iter()
            .enumerate()
            .filter(|(i, row)| {
                if index < 0 {
                    row.checked
                } else {
                    *i == index as usize
                }
            })
            .map(|(_, row)| row.id.to_string())
            .collect();
        s.change(&app, Edit::Restore(ids));
    });
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_save_policy(move |draft| {
        let app = weak.unwrap();
        let ui = app.global::<TrashHub>();
        if !ui.get_policy() {
            return;
        }
        if let Ok(days @ 0..=3650) = draft.parse::<u32>() {
            s.change(&app, Edit::Policy(days));
        }
    });
    let weak = app.as_weak();
    ui.on_empty(move || {
        let app = weak.unwrap();
        let Some(token) = state
            .page
            .borrow()
            .as_ref()
            .map(|p| p.token.clone())
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        state.change(&app, Edit::Empty(token));
    });
}
