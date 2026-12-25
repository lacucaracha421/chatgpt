//! Keep import follow-up actions tied to the original batch and folder.
//! Source paths live only in the pending dialog, never in Slint or a log.
use super::{allowed, clear, notify, Batch, Editor, Library, Pending, Transfer, Trial};
use crate::{layout::Images, library, related, PostImage};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

#[derive(Clone, Default)]
pub(super) struct Report {
    added: usize,
    reviews: usize,
    failed: Vec<(PathBuf, &'static str)>,
    existing: Vec<(String, String)>,
}

fn filename(path: &Path) -> &str {
    path.file_name().and_then(|n| n.to_str()).unwrap_or("파일")
}

impl Report {
    fn present(&self, ui: &Transfer, summary: &str) {
        let failed = self
            .failed
            .iter()
            .map(|(_, reason)| SharedString::from(*reason))
            .collect::<Vec<_>>();
        let files = self
            .failed
            .iter()
            .map(|(path, _)| filename(path))
            .chain(self.existing.iter().map(|(name, _)| name.as_str()))
            .map(SharedString::from)
            .collect::<Vec<_>>();
        ui.set_result(summary.into());
        ui.set_failures(ModelRc::new(VecModel::from(failed)));
        ui.set_result_files(ModelRc::new(VecModel::from(files)));
        ui.set_review_count(self.reviews as i32);
    }

    fn summary(&self) -> String {
        [
            ("추가", self.added),
            ("중복", self.existing.len()),
            ("검토 대기", self.reviews),
            ("실패", self.failed.len()),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(label, n)| format!("{label} {n}개"))
        .collect::<Vec<_>>()
        .join(" · ")
    }
}

type Saved = Result<(String, Option<Report>), &'static str>;

#[cfg(feature = "home-account")]
fn save(editor: &Editor, batch: Batch, view: slint::Weak<Trial>) -> Saved {
    if batch.files.is_empty() && !batch.owner.is_empty() {
        use app_lib::library::characters::Error;
        let added = editor
            .inner
            .drop_into_group(&batch.owner, &batch.target, &batch.ids)
            .map_err(|e| match e {
                Error::Invalid(message) => message,
                Error::Stale | Error::NotFound => "그룹 변경 감지 · 다시 시도",
                _ => "그룹에 넣기 실패 · 다시 시도",
            })?;
        let same = batch.ids.len() - added;
        return Ok((
            match (added, same) {
                (0, _) => "이미 이 그룹에 있는 에셋".into(),
                (n, 0) => format!("에셋 {n}개 그룹에 넣음"),
                (n, same) => format!("에셋 {n}개 그룹에 넣음 · {same}개는 이미 있음"),
            },
            None,
        ));
    }
    if batch.files.is_empty() {
        editor.inner.manage_assets("folder-move", &batch.ids, &batch.target)?;
        return Ok((format!("에셋 {}개를 폴더로 이동 완료", batch.ids.len()), None));
    }

    let mut report = batch.report;
    let mut paths = Vec::new();
    let mut originals = Vec::new();
    let mut rejected = 0;
    for path in batch.files {
        // Recheck the path on every retry, including after a file was replaced.
        let resolved = if !library::local(&path) {
            Err("이 컴퓨터에 있는 파일만 가져오기 가능")
        } else {
            path.canonicalize()
                .map_err(|_| "원본 파일 확인 필요")
                .and_then(|p| {
                    if !library::local(&p) {
                        Err("이 컴퓨터에 있는 파일만 가져오기 가능")
                    } else if !p.is_file() {
                        Err("일반 파일만 가져오기 가능")
                    } else {
                        Ok(p)
                    }
                })
        };
        match resolved {
            Ok(resolved) => {
                paths.push(resolved);
                originals.push(path);
            }
            Err(reason) => {
                report.failed.push((path, reason));
                rejected += 1;
            }
        }
    }
    let folder = (!batch.target.is_empty()).then_some(batch.target);
    let imported = editor.inner.import_dropped(paths, folder, move |n| {
        let _ = view.upgrade_in_event_loop(move |app| {
            app.global::<Transfer>().set_progress((n + rejected) as i32)
        });
    });
    report.added += imported.added;
    report.reviews += imported.reviews;
    for (index, id) in imported.existing {
        report
            .existing
            .push((filename(&originals[index]).to_owned(), id));
    }
    for (index, reason) in imported.failures {
        report.failed.push((originals[index].clone(), reason));
    }
    let details = !report.failed.is_empty() || !report.existing.is_empty() || report.reviews > 0;
    Ok((report.summary(), details.then_some(report)))
}

#[cfg(not(feature = "home-account"))]
fn save(_: &Editor, _: Batch, _: slint::Weak<Trial>) -> Saved {
    Err("읽기 전용")
}

fn submit(app: &Trial, library: &Library, pending: &Pending, retry: Option<i32>) {
    let ui = app.global::<Transfer>();
    if !ui.get_open() || ui.get_collecting() || !allowed(app) {
        return;
    }
    let mut batch = pending.borrow().clone();
    if let Some(index) = retry {
        if ui.get_result().is_empty() || batch.report.failed.is_empty() {
            return;
        }
        batch.files = if index == -1 {
            batch
                .report
                .failed
                .drain(..)
                .map(|(path, _)| path)
                .collect()
        } else if (index as usize) < batch.report.failed.len() {
            vec![batch.report.failed.remove(index as usize).0]
        } else {
            return;
        };
        ui.set_count(batch.files.len() as i32);
    } else if !ui.get_result().is_empty() {
        return;
    } else if batch.session != app.get_session() {
        ui.set_problem("목록 변경 · 취소 후 다시 시도".into());
        return;
    }
    ui.set_problem(Default::default());
    ui.set_progress(0);
    ui.set_saving(true);
    let state = pending.clone();
    let view = app.as_weak();
    library.write(
        app,
        move |editor| save(editor, batch, view),
        move |app, result| {
            let ui = app.global::<Transfer>();
            ui.set_saving(false);
            match result {
                Err(reason) if !app.get_private_mode() => ui.set_problem(reason.into()),
                Err(_) => clear(&app, &state),
                Ok((message, report)) => {
                    if let Some(report) = report.filter(|_| !app.get_private_mode()) {
                        report.present(&ui, &message);
                        let mut stored = state.borrow_mut();
                        stored.files.clear();
                        stored.report = report;
                    } else {
                        clear(&app, &state);
                        notify(&app, &message, Vec::new());
                    }
                    app.set_folders_ready(false);
                    app.invoke_request_counts();
                    if app.get_private_mode() {
                        app.set_pending_refresh(true);
                    } else {
                        app.invoke_reload_assets();
                    }
                }
            }
        },
    );
}

pub(super) fn attach(app: &Trial, library: Rc<Library>, pending: Pending) {
    let ui = app.global::<Transfer>();
    let (weak, db, state) = (app.as_weak(), library.clone(), pending.clone());
    ui.on_confirm(move || submit(&weak.unwrap(), &db, &state, None));
    let (weak, state) = (app.as_weak(), pending.clone());
    ui.on_retry(move |i| submit(&weak.unwrap(), &library, &state, Some(i)));
    let weak = app.as_weak();
    ui.on_result_action(move |i| {
        let app = weak.unwrap();
        let ui = app.global::<Transfer>();
        if !allowed(&app) || !ui.get_open() || ui.get_result().is_empty() {
            return;
        }
        if i == -1 && ui.get_review_count() > 0 {
            clear(&app, &pending);
            app.invoke_visit(5, "similarity".into(), Default::default());
        } else if let Some((_, id)) = pending.borrow().report.existing.get(i as usize) {
            ui.invoke_lookup(id.as_str().into());
        }
    });
}

// Use the transient viewer so an existing image outside this folder, search
// or page opens without changing the user's gallery filters or selection.
pub(crate) fn bind_viewer(app: &Trial, root: PathBuf, queue: related::Group) {
    let weak = app.as_weak();
    app.global::<Transfer>().on_lookup(move |id| {
        let app = weak.unwrap();
        let ui = app.global::<Transfer>();
        if !allowed(&app) || !ui.get_open() || app.get_current() >= 0 || app.get_post_mode() {
            return;
        }
        ui.set_problem(Default::default());
        ui.set_saving(true);
        let (session, safe) = (app.get_session(), app.get_safe_only());
        let (root, queue, weak) = (root.clone(), queue.clone(), weak.clone());
        let id = id.to_string();
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = send.send(library::refresh_gallery(&root, &id, safe).ok().flatten());
        });
        slint::spawn_local(async move {
            let item = receive.await.ok().flatten();
            let Some(app) = weak.upgrade() else { return };
            let ui = app.global::<Transfer>();
            ui.set_saving(false);
            if app.get_private_mode() || safe != app.get_safe_only() {
                ui.invoke_cancel();
                return;
            }
            let Some(item) = item.filter(|_| session == app.get_session() && allowed(&app)) else {
                ui.set_problem("현재 열 수 없는 에셋".into());
                return;
            };
            app.set_siblings(ModelRc::new(VecModel::from(vec![PostImage {
                title: item.title.as_str().into(),
                active: true,
                ..Default::default()
            }])));
            queue.replace(Some(Images::catalog(vec![item])));
            ui.set_open(false);
            app.invoke_post_image(0);
        })
        .unwrap();
    });
}
