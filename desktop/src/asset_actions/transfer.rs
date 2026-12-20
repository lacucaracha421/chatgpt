//! Capture IDs on lift and the destination on release. Files from the
//! operating system remain pending until the user explicitly imports them.
use super::{notify, AssetActions, Editor, Library, Trial};
use crate::{drop_preview, Transfer};
use slint::{ComponentHandle, Model, Timer};
use std::{cell::RefCell, path::PathBuf, rc::Rc, time::Duration};

#[derive(Clone, Default)]
struct Batch {
    session: i32,
    ids: Vec<String>,
    rows: Vec<i32>,
    files: Vec<PathBuf>,
    target: String,
    album: bool,
}
type Pending = Rc<RefCell<Batch>>;

fn clear(app: &Trial, pending: &Pending) {
    let ui = app.global::<Transfer>();
    let focused = ui.get_open() || ui.get_dragging();
    pending.replace(Batch::default());
    ui.set_open(false);
    ui.set_collecting(false);
    ui.set_dragging(false);
    ui.set_album(false);
    ui.set_key(Default::default());
    ui.set_destination(Default::default());
    ui.set_filename(Default::default());
    ui.set_problem(Default::default());
    ui.set_progress(0);
    ui.set_count(0);
    if focused {
        app.invoke_finish_asset_command();
    }
}

fn allowed(app: &Trial) -> bool {
    app.get_allow_asset_edit()
        && !app.get_private_mode()
        && !app.get_loading()
        && !app.get_folder_saving()
        && !app.global::<Transfer>().get_saving()
        && !app.global::<AssetActions>().get_busy()
}

#[cfg(feature = "home-account")]
fn save(editor: &Editor, batch: Batch, view: slint::Weak<Trial>) -> Result<String, &'static str> {
    if batch.files.is_empty() {
        let (op, verb) = if batch.album {
            ("album-add", "앨범에 추가했어요")
        } else {
            ("folder-move", "폴더로 옮겼어요")
        };
        editor.inner.manage_assets(op, &batch.ids, &batch.target)?;
        return Ok(format!("에셋 {}개를 {verb}", batch.ids.len()));
    }

    // Do not change the drop preview's local-file policy for imports.
    let files = batch
        .files
        .into_iter()
        .map(|path| {
            if !crate::library::local(&path) {
                return None;
            }
            let path = path.canonicalize().ok()?;
            (crate::library::local(&path) && path.is_file()).then_some(path)
        })
        .collect::<Option<Vec<_>>>()
        .ok_or("이 컴퓨터에 있는 파일만 가져올 수 있어요.")?;
    let folder = (!batch.target.is_empty()).then_some(batch.target);
    let report = editor.inner.import_dropped(files, folder, move |n| {
        let _ =
            view.upgrade_in_event_loop(move |app| app.global::<Transfer>().set_progress(n as i32));
    });
    let mut parts = Vec::new();
    for (label, n) in [
        ("추가", report.added),
        ("중복", report.duplicates),
        ("검토 대기", report.reviews),
        ("실패", report.failed),
    ] {
        if n > 0 {
            parts.push(format!("{label} {n}개"));
        }
    }
    Ok(parts.join(" · "))
}

#[cfg(not(feature = "home-account"))]
fn save(_: &Editor, _: Batch, _: slint::Weak<Trial>) -> Result<String, &'static str> {
    Err("읽기 전용이에요")
}

#[cfg(all(windows, feature = "home-account"))]
fn drag_out(app: &Trial, pending: &Pending, library: &Library) {
    use slint::winit_030::WinitWindowAccessor;
    use std::sync::Mutex;
    let ui = app.global::<Transfer>();
    if !allowed(app) || !ui.get_dragging() || ui.get_exporting() {
        return;
    }
    let batch = pending.borrow().clone();
    if batch.session != app.get_session() || batch.ids.is_empty() {
        return;
    }
    let safe = app.get_safe_only();
    ui.set_exporting(true);
    let pending = pending.clone();
    library.write(
        app,
        move |editor| editor.inner.stage_drag(&batch.ids, safe),
        move |app, result| {
            slint::spawn_local(async move {
                let owner = app.window().winit_window().await;
                let ui = app.global::<Transfer>();
                ui.set_exporting(false);
                if !ui.get_dragging()
                    || batch.session != app.get_session()
                    || !allowed(&app)
                    || safe != app.get_safe_only()
                {
                    return;
                }
                let (width, height) = (
                    app.window()
                        .size()
                        .to_logical(app.window().scale_factor())
                        .width,
                    app.window()
                        .size()
                        .to_logical(app.window().scale_factor())
                        .height,
                );
                if ui.get_px() >= 0.
                    && ui.get_py() >= 0.
                    && ui.get_px() < width
                    && ui.get_py() < height
                {
                    return;
                }
                clear(&app, &pending);
                let Ok(owner) = owner else {
                    return;
                };
                let (files, preview, retain) = match result {
                    Ok(v) => v,
                    Err(e) => {
                        notify(&app, e, vec![]);
                        return;
                    }
                };
                #[link(name = "user32")]
                extern "system" {
                    fn GetAsyncKeyState(key: i32) -> i16;
                }
                // OLE will treat an already released primary button as a drop.
                // SAFETY: VK_LBUTTON and VK_RBUTTON are scalar virtual key codes.
                if unsafe { GetAsyncKeyState(1) >= 0 && GetAsyncKeyState(2) >= 0 } {
                    return;
                }
                let guard = Mutex::new(Some(retain));
                ui.set_exporting(true);
                let sent = drag::start_drag(
                    &*owner,
                    drag::DragItem::Files(files),
                    drag::Image::File(preview),
                    move |outcome, _| {
                        if matches!(outcome, drag::DragResult::Dropped) {
                            if let Some(keep) = guard
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .take()
                            {
                                keep();
                            }
                        }
                    },
                    drag::Options {
                        mode: drag::DragMode::Copy,
                        ..Default::default()
                    },
                );
                ui.set_exporting(false);
                if sent.is_err() && !app.get_private_mode() {
                    notify(&app, "탐색기로 파일을 복사하지 못했어요.", vec![]);
                }
            })
            .unwrap();
        },
    );
}

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    let ui = app.global::<Transfer>();
    let pending = Pending::default();
    #[cfg(all(windows, feature = "home-account"))]
    {
        let (weak, db, state) = (app.as_weak(), library.clone(), pending.clone());
        ui.on_outside(move || drag_out(&weak.unwrap(), &state, &db));
    }
    #[cfg(feature = "home-account")]
    {
        let (weak, db) = (app.as_weak(), library.clone());
        ui.on_prepare_video(move |index| {
            let app = weak.unwrap();
            let ui = app.global::<Transfer>();
            if !allowed(&app) || app.get_safe_only() || !ui.get_preparing().is_empty() {
                return;
            }
            let Some(state) = app.get_video_states().row_data(index as usize) else {
                return;
            };
            if !matches!(state, 1 | 3) {
                return;
            }
            let id = app.global::<AssetActions>().invoke_asset_id(index);
            if id.is_empty() {
                return;
            }
            ui.set_preparing(id.clone());
            db.write(
                &app,
                move |e| e.inner.prepare_one_video(id.as_str(), state == 3),
                move |app, result| {
                    app.global::<Transfer>().set_preparing(Default::default());
                    if app.get_private_mode() || app.get_current() >= 0 || app.get_loading() {
                        app.set_pending_refresh(true);
                        return;
                    }
                    app.invoke_request_counts();
                    app.invoke_reload_assets();
                    notify(
                        &app,
                        result.err().unwrap_or("영상 미리보기를 준비했어요."),
                        vec![],
                    );
                },
            );
        });
    }
    let (weak, state) = (app.as_weak(), pending.clone());
    ui.on_cancel(move || {
        let app = weak.unwrap();
        if !app.global::<Transfer>().get_saving() {
            clear(&app, &state);
        }
    });
    let (weak, state) = (app.as_weak(), pending.clone());
    ui.on_start(move |rows| {
        let app = weak.unwrap();
        if !allowed(&app)
            || app.global::<Transfer>().get_exporting()
            || !app.get_can_drop()
            || rows.row_count() == 0
        {
            return;
        }
        let actions = app.global::<AssetActions>();
        let ids = rows
            .iter()
            .map(|i| actions.invoke_asset_id(i).to_string())
            .collect::<Vec<_>>();
        if ids.iter().any(String::is_empty) {
            return;
        }
        let ui = app.global::<Transfer>();
        ui.set_count(ids.len() as i32);
        state.replace(Batch {
            ids,
            rows: rows.iter().collect(),
            session: app.get_session(),
            ..Batch::default()
        });
        ui.set_dragging(true);
    });
    let (weak, state) = (app.as_weak(), pending.clone());
    ui.on_release(move || {
        // Let Slint deliver the final pointer move to the target binding.
        let (view, state) = (weak.clone(), state.clone());
        Timer::single_shot(Duration::from_millis(12), move || {
            let Some(app) = view.upgrade() else {
                return;
            };
            let ui = app.global::<Transfer>();
            if !ui.get_dragging() {
                return;
            }
            if !allowed(&app)
                || ui.get_key().is_empty()
                || state.borrow().session != app.get_session()
            {
                clear(&app, &state);
                return;
            }
            if ui.get_album() && ui.get_key() == ":choose-album" {
                let rows = std::mem::take(&mut state.borrow_mut().rows);
                clear(&app, &state);
                app.global::<AssetActions>().invoke_begin(
                    "album-add".into(),
                    slint::ModelRc::new(slint::VecModel::from(rows)),
                );
                return;
            }
            {
                let mut batch = state.borrow_mut();
                batch.target = ui.get_key().to_string();
                batch.album = ui.get_album();
            }
            ui.set_dragging(false);
            ui.set_open(true);
        });
    });
    let (weak, state) = (app.as_weak(), pending.clone());
    ui.on_offer(move |path| {
        let app = weak.unwrap();
        let ui = app.global::<Transfer>();
        if !allowed(&app) || (!ui.get_collecting() && !app.get_can_drop()) {
            return;
        }
        let path = PathBuf::from(path.as_str());
        if !ui.get_collecting() {
            state.replace(Batch {
                target: app.get_folder_id().to_string(),
                session: app.get_session(),
                ..Batch::default()
            });
            app.invoke_cancel_peek();
            ui.set_destination(app.get_transfer_folder());
            ui.set_filename(
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("파일")
                    .into(),
            );
            ui.set_collecting(true);
            ui.set_open(true);
            let view = weak.clone();
            Timer::single_shot(Duration::from_millis(60), move || {
                if let Some(app) = view.upgrade() {
                    app.global::<Transfer>().set_collecting(false);
                }
            });
        }
        let mut batch = state.borrow_mut();
        batch.files.push(path);
        ui.set_count(batch.files.len() as i32);
    });
    let (weak, state) = (app.as_weak(), pending.clone());
    ui.on_preview(move || {
        let app = weak.unwrap();
        let ui = app.global::<Transfer>();
        if !ui.get_open() || ui.get_collecting() || !allowed(&app) {
            return;
        }
        let preview = match state.borrow().files.as_slice() {
            [path] => Some(path.clone()),
            _ => None,
        };
        if let Some(path) = preview {
            clear(&app, &state);
            drop_preview::show(&app, path);
        }
    });
    let weak = app.as_weak();
    ui.on_confirm(move || {
        let app = weak.unwrap();
        let ui = app.global::<Transfer>();
        if !ui.get_open() || ui.get_collecting() || !allowed(&app) {
            return;
        }
        let batch = pending.borrow().clone();
        if batch.session != app.get_session() {
            ui.set_problem("목록이 바뀌었어요. 취소하고 다시 시도해 주세요.".into());
            return;
        }
        ui.set_problem(Default::default());
        ui.set_saving(true);
        let state = pending.clone();
        let view = app.as_weak();
        library.write(
            &app,
            move |editor| save(editor, batch, view),
            move |app, result| {
                let ui = app.global::<Transfer>();
                ui.set_saving(false);
                match result {
                    Err(reason) if !app.get_private_mode() => ui.set_problem(reason.into()),
                    Err(_) => clear(&app, &state),
                    Ok(message) => {
                        clear(&app, &state);
                        app.set_folders_ready(false);
                        app.invoke_request_counts();
                        if app.get_private_mode() {
                            app.set_pending_refresh(true);
                        } else {
                            app.invoke_reload_assets();
                        }
                        notify(&app, &message, Vec::new());
                    }
                }
            },
        );
    });
}
