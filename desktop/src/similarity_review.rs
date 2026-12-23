//! A read never opens a writer or releases a quarantined import. Compare only
//! valid pairs, then let the existing desktop transaction decide by review ID.
use crate::{home_notes::Editor, Similarity, Trial};
use slint::ComponentHandle;
use std::{path::PathBuf, sync::Arc};

#[cfg(not(feature = "home-account"))]
pub fn attach(
    app: &Trial,
    _root: Option<PathBuf>,
    _writer: impl Fn() -> Option<Arc<Editor>> + 'static,
) {
    let weak = app.as_weak();
    app.global::<Similarity>().on_load(move || {
        weak.unwrap()
            .global::<Similarity>()
            .set_problem("이 버전에서는 유사 이미지 검토 미지원".into())
    });
}

#[cfg(feature = "home-account")]
pub use implementation::attach;

#[cfg(feature = "home-account")]
mod implementation {
    use super::*;
    use crate::{asset_actions::editing::editor, details, layout::Images, library, loader};
    use app_lib::library::{
        models::{AccountRole, ClueKey, ClueSide, ImageSimilarityScan},
        MemoEditor,
    };
    use rusqlite::OptionalExtension;
    use slint::{Image, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
    use std::{
        path::Path,
        rc::Rc,
        sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    };

    const READ: &str = "유사 이미지 목록 불러오기 실패";
    type Result<T> = std::result::Result<T, &'static str>;
    type Pixels = SharedPixelBuffer<Rgb8Pixel>;
    struct Pair {
        id: String,
        historical: bool,
        total: i32,
        left: Pixels,
        right: Pixels,
        a: [String; 4],
        b: [String; 4],
        evidence: [i32; 4],
        recommended: i32,
        reason: String,
    }

    fn side(item: &library::Item, role: AccountRole) -> [String; 4] {
        let host = url::Url::parse(&item.source)
            .ok()
            .and_then(|url| {
                url.host_str()
                    .map(|s| s.trim_start_matches("www.").to_owned())
            })
            .unwrap_or_else(|| "—".into());
        let handle = item.handle.trim().trim_start_matches('@');
        let account = if matches!(
            host.as_str(),
            "x.com" | "twitter.com" | "mobile.twitter.com"
        ) && !handle.is_empty()
        {
            format!("@{handle}")
        } else {
            host
        };
        let label = match role {
            AccountRole::Artist => "작가",
            AccountRole::Reposter => "퍼온 계정",
            AccountRole::Unknown => "알 수 없음",
        };
        let ext = item
            .original
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_uppercase();
        let format = if ext == "JPG" { "JPEG" } else { &ext };
        [
            format!("{account}  ·  {label}"),
            details::date(&item.published, &item.current_year),
            format!("{} × {}", item.width, item.height),
            format!("{}  ·  {format}", details::size(item.byte_size)),
        ]
    }
    fn load(root: &Path, scope: &str) -> Result<(Option<Pair>, Option<ImageSimilarityScan>)> {
        let root = library::local_root(root).map_err(|_| READ)?;
        let (mut db, _guards) = library::account_connection(&root).ok_or(READ)?;
        let tx = db.transaction().map_err(|_| READ)?;
        let scan = MemoEditor::scan_status(&tx)?;
        let pairs = library::review_pairs();
        let sql = format!(
            "SELECT r.id, r.review_kind='historical', a.id, b.id, count(*) OVER()
                           {pairs} AND (?1='' OR EXISTS(
              WITH RECURSIVE scope(id) AS (
                SELECT ?1 UNION SELECT c.id FROM classification_entries c JOIN scope s ON s.id=c.parent_id
                WHERE NOT EXISTS(SELECT 1 FROM character_series child WHERE child.classification_id=c.id)
              ) SELECT 1 FROM asset_classifications ac JOIN scope ON scope.id=ac.classification_id
                WHERE ac.asset_id IN (a.id,b.id)
            )) ORDER BY r.created_at,r.id LIMIT 1"
        );
        let found = tx
            .query_row(&sql, [scope], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, bool>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i32>(4)?,
                ))
            })
            .optional()
            .map_err(|_| READ)?;
        let Some((id, historical, left, right, total)) = found else {
            return Ok((None, scan));
        };
        let columns = library::item_columns();
        let eligible = library::eligibility().replace("asset.status='normal'", "asset.status=?2");
        let item = |id: &str, status: &str| {
            tx.query_row(
                &format!("SELECT {columns} FROM assets asset WHERE asset.id=?1 AND {eligible}"),
                [id, status],
                |r| library::read_item(&root, r),
            )
            .map_err(|_| READ)
        };
        let a = item(&left, "normal")?;
        let b = item(&right, if historical { "normal" } else { "review" })?;
        let (clues, key, favoured, ar, br) = MemoEditor::review_clues(&tx, &left, &right)?;
        drop(tx);
        let number = |side| match side {
            Some(ClueSide::A) => 1,
            Some(ClueSide::B) => 2,
            None => 0,
        };
        let recommended = number(favoured);
        let evidence = [clues.account, clues.posted, clues.resolution, clues.bytes].map(number);
        let who = match (historical, recommended) {
            (true, 1) => "A",
            (true, _) => "B",
            (false, 1) => "기존 이미지",
            _ => "새 이미지",
        };
        let reason = match key {
            Some(ClueKey::Account) => {
                if (if recommended == 1 { ar } else { br }) == AccountRole::Artist {
                    format!("작가 계정에 올라온 {who}를 권장합니다.")
                } else {
                    format!("퍼온 계정이 아닌 {who}를 권장합니다.")
                }
            }
            Some(ClueKey::Posted) => format!("먼저 올라온 {who}를 권장합니다."),
            Some(ClueKey::Resolution) => format!("해상도가 더 큰 {who}를 권장합니다."),
            Some(ClueKey::Bytes) => format!("파일이 더 큰 {who}를 권장합니다."),
            None => "단서가 같거나 없어 권장하지 않습니다.".into(),
        };
        let labels = (side(&a, ar), side(&b, br));
        let images = Images::catalog(vec![a, b]);
        let decode =
            |i| loader::decode(None, &images, i, true).map_err(|_| "원본 이미지 열기 실패");
        Ok((
            Some(Pair {
                id,
                historical,
                total,
                left: decode(0)?,
                right: decode(1)?,
                a: labels.0,
                b: labels.1,
                evidence,
                recommended,
                reason,
            }),
            scan,
        ))
    }

    fn status(ui: &Similarity, scan: Option<&ImageSimilarityScan>) {
        let Some(s) = scan else {
            ui.set_scan_label("기존 보관함 검사".into());
            ui.set_scan_info("저장된 이미지끼리 비교해 유사 항목 검색".into());
            ui.set_progress(0.);
            return;
        };
        ui.set_scan_label(
            if s.completed {
                "다시 검사"
            } else {
                "검사 이어가기"
            }
            .into(),
        );
        let info = if s.completed {
            format!("검사 완료 · 검토 {}건 발견", s.reviews_created)
        } else {
            format!(
                "{} · {} / {}쌍",
                if ui.get_running() {
                    "검사 중"
                } else {
                    "일시 중지"
                },
                s.compared_pairs,
                s.total_pairs
            )
        };
        ui.set_scan_info(
            if ui.get_review_id().is_empty() {
                format!(
                    "{info}   ·   {}개 대상   ·   해시 미준비 {}개",
                    s.total_assets, s.skipped_assets
                )
            } else {
                info
            }
            .into(),
        );
        ui.set_progress((s.compared_pairs as f32 / s.total_pairs.max(1) as f32).min(1.));
    }

    fn clear(ui: &Similarity) {
        ui.set_editable(false);
        ui.set_review_id(Default::default());
        ui.set_total(0);
        ui.set_left(Default::default());
        ui.set_right(Default::default());
        ui.set_a(Default::default());
        ui.set_b(Default::default());
        ui.set_evidence(Default::default());
        ui.set_reason(Default::default());
        ui.set_recommended(0);
    }
    fn present(ui: &Similarity, p: Pair) {
        ui.set_total(p.total);
        ui.set_initial(ui.get_initial().max(p.total));
        ui.set_historical(p.historical);
        ui.set_left(Image::from_rgb8(p.left));
        ui.set_right(Image::from_rgb8(p.right));
        ui.set_a(ModelRc::new(VecModel::from(p.a.map(Into::into).to_vec())));
        ui.set_b(ModelRc::new(VecModel::from(p.b.map(Into::into).to_vec())));
        ui.set_evidence(ModelRc::new(VecModel::from(p.evidence.to_vec())));
        ui.set_reason(p.reason.into());
        ui.set_recommended(p.recommended);
        ui.set_review_id(p.id.into());
    }

    struct Controller {
        root: Option<PathBuf>,
        writer: Box<dyn Fn() -> Option<Arc<Editor>>>,
        epoch: Arc<AtomicUsize>,
        stop: Arc<AtomicBool>,
    }
    impl Controller {
        fn read(&self, app: &Trial, committed: bool) {
            let ui = app.global::<Similarity>();
            if app.get_private_mode() || ui.get_running() || ui.get_saving() {
                return;
            }
            ui.set_problem(Default::default());
            // Keep the current presentation in place until both replacements are ready.
            let Some(path) = self.root.clone() else {
                clear(&ui);
                return;
            };
            if app.get_safe_only() {
                clear(&ui);
                ui.set_problem("검토 전 등급 필터 해제 필요".into());
                return;
            }
            let epoch = self.epoch.clone();
            let ticket = epoch.fetch_add(1, Ordering::Relaxed) + 1;
            let weak = app.as_weak();
            ui.set_busy(true);
            let scope = ui.get_series_filter().to_string();
            std::thread::spawn(move || {
                let data = load(&path, &scope);
                let _ = weak.upgrade_in_event_loop(move |app| {
                    if epoch.load(Ordering::Relaxed) != ticket {
                        return;
                    }
                    let ui = app.global::<Similarity>();
                    ui.set_busy(false);
                    if app.get_private_mode() || app.get_safe_only() {
                        clear(&ui);
                        return;
                    }
                    match data {
                        Ok((pair, scan)) => {
                            if let Some(pair) = pair {
                                present(&ui, pair);
                            } else {
                                clear(&ui);
                            }
                            status(&ui, scan.as_ref());
                            ui.set_editable(app.get_allow_asset_edit());
                        }
                        Err(message) => {
                            clear(&ui);
                            ui.set_problem(
                                if committed {
                                    "선택 저장 완료 · 다음 검토 목록 불러오기 실패"
                                } else {
                                    message
                                }
                                .into(),
                            );
                        }
                    }
                });
            });
        }

        fn edit(self: &Rc<Self>, app: &Trial, decision: Option<String>) {
            let ui = app.global::<Similarity>();
            if app.get_private_mode()
                || app.get_safe_only()
                || !app.get_allow_asset_edit()
                || !ui.get_editable()
                || ui.get_busy()
                || ui.get_saving()
            {
                return;
            }
            if ui.get_running() {
                if decision.is_none() {
                    self.stop.store(true, Ordering::Relaxed);
                }
                return;
            }
            let id = ui.get_review_id().to_string();
            let scan = decision.is_none();
            if !scan && id.is_empty() {
                return;
            }
            let path = self.root.clone();
            let writer = (self.writer)();
            let stop = self.stop.clone();
            stop.store(false, Ordering::Relaxed);
            let epoch = self.epoch.clone();
            let ticket = epoch.load(Ordering::Relaxed);
            ui.set_running(scan);
            ui.set_saving(!scan);
            ui.set_problem(Default::default());
            let weak = app.as_weak();
            let progress = weak.clone();
            let state = self.clone();
            let (send, recv) = futures_channel::oneshot::channel();
            std::thread::spawn(move || {
                let work = || -> Result<()> {
                    let e = editor(path, writer)?;
                    if let Some(value) = decision {
                        return e.inner.decide_similarity(&id, &value);
                    }
                    let mut cursor = String::new();
                    while epoch.load(Ordering::Relaxed) == ticket && !stop.load(Ordering::Relaxed) {
                        let step = e.inner.scan_similarity(&cursor)?;
                        if step.completed {
                            break;
                        }
                        cursor = step.id.clone();
                        let epoch = epoch.clone();
                        if progress
                            .upgrade_in_event_loop(move |app| {
                                if epoch.load(Ordering::Relaxed) == ticket
                                    && !app.get_private_mode()
                                {
                                    status(&app.global::<Similarity>(), Some(&step));
                                }
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                    Ok(())
                };
                let _ = send.send(work());
            });
            slint::spawn_local(async move {
                let result = recv.await.unwrap_or(Err("작업 실패"));
                let Some(app) = weak.upgrade() else { return };
                let ui = app.global::<Similarity>();
                if result.is_ok() {
                    ui.invoke_updated();
                }
                if state.epoch.load(Ordering::Relaxed) != ticket {
                    return;
                }
                ui.set_running(false);
                ui.set_saving(false);
                match result {
                    Ok(()) => state.read(&app, !scan),
                    Err(error) => ui.set_problem(error.into()),
                }
            })
            .unwrap();
        }
    }
    pub fn attach(
        app: &Trial,
        root: Option<PathBuf>,
        writer: impl Fn() -> Option<Arc<Editor>> + 'static,
    ) {
        let state = Rc::new(Controller {
            root,
            writer: Box::new(writer),
            epoch: Default::default(),
            stop: Default::default(),
        });
        let ui = app.global::<Similarity>();
        let (weak, s) = (app.as_weak(), state.clone());
        ui.on_load(move || s.read(&weak.unwrap(), false));
        let (weak, s) = (app.as_weak(), state.clone());
        ui.on_decide(move |value| s.edit(&weak.unwrap(), Some(value.to_string())));
        let (weak, s) = (app.as_weak(), state.clone());
        ui.on_scan(move || s.edit(&weak.unwrap(), None));
        let weak = app.as_weak();
        ui.on_leave(move || {
            state.epoch.fetch_add(1, Ordering::Relaxed);
            let app = weak.unwrap();
            let ui = app.global::<Similarity>();
            clear(&ui);
            ui.set_initial(0);
            ui.set_scan_info(Default::default());
            ui.set_scan_label(Default::default());
            ui.set_problem(Default::default());
            ui.set_busy(false);
            ui.set_running(false);
            ui.set_saving(false);
        });
    }
}
