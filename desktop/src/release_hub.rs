//! Calendar and volume ledger. Keep the date browser for individual Home days.
mod data;
use crate::{home_notes::Editor, works, ReleaseCard, ReleaseHub, Trial};
pub(crate) use data::home_wishes;
use data::{Data, Item};

pub(crate) fn sample_wishes(today: chrono::NaiveDate) -> Vec<crate::library::releases::Release> {
    home_wishes(&data::sample_calendar(), today)
}
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

fn matches(title: &str, query: &str) -> bool {
    let folded = title.to_lowercase().replace(' ', "");
    folded.contains(query) || crate::find::initials(&folded).contains(query)
}

fn card(v: &Item, idx: usize) -> ReleaseCard {
    ReleaseCard {
        source_index: idx as i32,
        id: v.id.as_str().into(),
        title: v.title.as_str().into(),
        original: v.original.as_str().into(),
        subtitle: v.subtitle.as_str().into(),
        info: v.info.as_str().into(),
        date: v.date.as_str().into(),
        tag: v.countdown.as_str().into(),
        note: v.note.as_str().into(),
        available: ModelRc::new(VecModel::from(v.available.clone())),
        announced: ModelRc::new(VecModel::from(v.announced.clone())),
        undated: ModelRc::new(VecModel::from(v.undated.clone())),
        detail: v.detail.as_str().into(),
        wished: v.wished,
        unread: v.events.len() as i32,
        ..Default::default()
    }
}

fn project(ui: &ReleaseHub, data: &Data) {
    let q = ui.get_query().trim().to_lowercase().replace(' ', "");
    let books = ui.get_books();
    let tab = ui.get_tab() as usize;
    let mut cards = vec![];
    let cols = ui.get_columns().max(1) as usize;
    let mut counts = vec![0i32; 4];
    let mut wishes = 0;
    let mut recent = 0;
    let mut missing = 0;
    let mut soon = 0;
    let mut groups = BTreeMap::<&str, Vec<(usize, &Item)>>::new();
    let mut unread = HashSet::new();
    for (idx, v) in data.items.iter().enumerate() {
        unread.extend(v.events.iter());
        if v.wished {
            wishes += 1;
        }
        if !q.is_empty() && !matches(&v.title, &q) && !matches(&v.original, &q) {
            continue;
        }
        if books {
            counts[v.tab] += 1;
            if v.tab != tab && v.tab != 2 {
                continue;
            }
            missing += v.available.len();
            soon += v.announced.len();
            let mut c = card(v, idx);
            if !v.note.is_empty() {
                if !c.detail.is_empty() {
                    c.detail.push_str("\n");
                }
                c.detail.push_str("새 알림   ");
                c.detail.push_str(&v.note);
            }
            c.column = (cards.len() % cols) as i32;
            c.top = (cards.len() / cols) as f32 * ui.get_stride();
            cards.push(c);
        } else {
            if !v.outside {
                counts[0] += 1;
                counts[v.tab] += 1;
            }
            if (if ui.get_wishlist() {
                !v.wished
            } else {
                v.outside
            }) || (tab != 0 && v.tab != tab)
            {
                continue;
            }
            if v.group == "0" {
                recent += 1;
                if !ui.get_recent() {
                    continue;
                }
            }
            groups.entry(&v.group).or_default().push((idx, v));
        }
    }
    let mut y = if books {
        cards.len().div_ceil(cols) as f32 * ui.get_stride()
    } else {
        0.
    };
    for group in groups.values() {
        y += 42.;
        let mut col = 0;
        let mut start = 0;
        while start < group.len() {
            let v = group[start].1;
            let n = group[start..]
                .iter()
                .take_while(|(_, r)| r.date == v.date)
                .take(cols.min(4))
                .count();
            if col + n > cols {
                col = 0;
                y += ui.get_stride();
            }
            for k in 0..n {
                let (idx, r) = group[start + k];
                let mut c = card(r, idx);
                if start + k == 0 {
                    c.heading = format!("{}   {}개", r.heading, group.len()).into();
                }
                c.top = y;
                c.column = col as i32;
                c.span = if k == 0 { n as i32 } else { 0 };
                cards.push(c);
                col += 1;
            }
            start += n;
        }
        y += ui.get_stride();
    }
    // Reuse decoded covers when filtering, acknowledging notices or resizing.
    let art: HashMap<_, _> = ui
        .get_cards()
        .iter()
        .filter(|c| c.cover.size().width > 0)
        .map(|c| (c.id, c.cover))
        .collect();
    for c in &mut cards {
        if let Some(image) = art.get(&c.id) {
            c.cover = image.clone();
        }
    }
    ui.set_extent(y);
    ui.set_counts(ModelRc::new(VecModel::from(counts)));
    ui.set_wishes(wishes);
    ui.set_unread(unread.len() as i32);
    ui.set_recent_count(recent);
    ui.set_missing(missing as i32);
    ui.set_soon(soon as i32);
    let checked = &data.checked[if books { tab.min(1) } else { 0 }];
    ui.set_checked(
        chrono::DateTime::parse_from_rfc3339(checked)
            .map(|d| {
                d.with_timezone(&chrono::Local)
                    .format("%m.%d %H:%M 확인")
                    .to_string()
            })
            .unwrap_or_default()
            .into(),
    );
    ui.set_cards(ModelRc::new(VecModel::from(cards)));
    if ui.get_can_undo() {
        preview_read(ui, data);
    }
    ui.set_revision(ui.get_revision().wrapping_add(1));
}

fn preview_read(ui: &ReleaseHub, data: &Data) {
    ui.set_unread(0);
    let cards = ui.get_cards();
    for (i, mut card) in cards.iter().enumerate() {
        if card.unread > 0 {
            card.unread = 0;
            card.note = Default::default();
            card.detail = data.items[card.source_index as usize].detail.as_str().into();
            cards.set_row_data(i, card);
        }
    }
}

type Events = BTreeMap<String, Vec<String>>;
enum Update {
    Snapshot(Data, String),
    BooksRead(Events),
}

// The request captures every displayed event ID of each chosen work. Its
// generation stays current only while the same snapshot is on screen.
fn books_read(ui: &ReleaseHub, data: &mut Data, events: &Events) {
    let previous = data.items.len();
    data.items.retain_mut(|v| {
        if events.get(&v.id) == Some(&v.events) {
            if v.tab == 2 {
                // This work had a notice but no scheduled volumes.
                return false;
            }
            v.events.clear();
            v.note.clear();
        }
        true
    });
    if previous != data.items.len() {
        project(ui, data);
        return;
    }
    let unread: HashSet<_> = data.items.iter().flat_map(|v| &v.events).collect();
    ui.set_unread(unread.len() as i32);
    let cards = ui.get_cards();
    for (i, mut c) in cards.iter().enumerate() {
        if c.unread == 0 {
            continue;
        }
        let v = &data.items[c.source_index as usize];
        if v.events.is_empty() {
            c.unread = 0;
            c.note = Default::default();
            c.detail = v.detail.as_str().into();
            cards.set_row_data(i, c);
        }
    }
}

struct Request {
    op: String,
    books: bool,
    japan: bool,
    id: String,
    add: bool,
    events: Events,
    sync: bool,
}

#[cfg(feature = "home-account")]
fn load(editor: &Editor, req: Request, current: impl Fn() -> bool) -> Result<Update, &'static str> {
    let db = &editor.inner;
    let mut message = String::new();
    match req.op.as_str() {
        "watch" => db
            .pc_release_interest(&req.id, req.add)
            .map_err(|_| "관심 목록 변경 실패 · 다시 시도")?,
        "read" | "all" => {
            db.pc_release_read(req.books, req.events.clone())
                .map_err(|_| "알림 확인 실패 · 다시 시도")?;
            if req.books {
                return Ok(Update::BooksRead(req.events));
            }
        }
        "refresh" if req.books => {
            message = db
                .pc_refresh_books(req.japan, &current)
                .map_err(|_| "신간 정보 갱신 실패 · 연결 설정 확인 필요")?
        }
        "refresh" | "sync" if req.sync => {
            message = db
                .pc_refresh_calendar(req.op == "refresh", &current)
                .map_err(|_| "일정 갱신 실패 · 기존 일정 표시")?
                .into()
        }
        "refresh" => message = "서버 동기화 꺼짐 · 저장된 일정 불러오기 완료".into(),
        _ => {}
    }
    let raw = db
        .pc_release_snapshot(req.books)
        .map_err(|_| "발매 정보 읽기 실패 · 다시 시도")?;
    let today = chrono::Local::now().date_naive();
    Ok(Update::Snapshot(
        if req.books {
            data::books(&raw, today)
        } else {
            data::calendar(&raw, today, if req.op == "open" { &req.id } else { "" })
        },
        message,
    ))
}

fn reveal(ui: &ReleaseHub, id: &str) {
    if !id.is_empty() {
        if let Some(i) = ui.get_cards().iter().position(|card| card.id == id) {
            ui.set_detail(i as i32);
        }
    }
}

fn sample(req: &Request, state: &mut Data) {
    if req.op == "open" || req.op == "refresh" {
        *state = data::sample(req.books);
    }
    for v in &mut state.items {
        if req.op == "watch" && v.id == req.id {
            v.wished = req.add;
        }
        if req.events.contains_key(&v.id) {
            v.events.clear();
            v.note.clear();
        }
    }
}

pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
) {
    let ui = app.global::<ReleaseHub>();
    let state = Rc::new(RefCell::new(Data::default()));
    let epoch = Arc::new(AtomicUsize::new(0));
    let weak = app.as_weak();
    let model = state.clone();
    ui.on_filter(move || {
        let app = weak.unwrap();
        let ui = app.global::<ReleaseHub>();
        if ui.get_opened() {
            project(&ui, &model.borrow());
        }
    });
    let weak = app.as_weak();
    ui.on_cut(move |y, _| {
        let app = weak.unwrap();
        let rows = app.global::<ReleaseHub>().get_cards();
        let (mut lo, mut hi) = (0, rows.row_count());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if rows.row_data(mid).is_some_and(|c| c.top < y) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo as i32
    });
    bind_art(app, root.clone(), state.clone());
    let weak = app.as_weak();
    // Keep exactly the events visible at the time of the bulk action. The
    // authority only supports acknowledgements, so defer that write until expiry.
    let pending = RefCell::new(None::<Request>);
    let timer = slint::Timer::default();
    ui.on_request(move |op, id| {
        let app = weak.unwrap();
        let ui = app.global::<ReleaseHub>();
        let commit = op == "commit";
        if op == "undo" && pending.borrow_mut().take().is_some() {
            timer.stop();
            ui.set_can_undo(false);
            project(&ui, &state.borrow());
            ui.set_message("읽음 처리 취소".into());
            return;
        }
        if op == "close" {
            timer.stop();
            ui.set_can_undo(false);
            if let Some(original) = pending.borrow_mut().take() {
                #[cfg(feature = "home-account")]
                {
                    let editor = writer();
                    let path = root.clone();
                    let weak = app.as_weak();
                    let (tx, rx) = futures_channel::oneshot::channel();
                    std::thread::spawn(move || {
                        let result =
                            crate::asset_actions::editing::editor(path, editor).and_then(|ed| {
                                ed.inner
                                    .pc_release_read(original.books, original.events)
                                    .map_err(|_| "알림 확인 실패")
                            });
                        let _ = tx.send(result);
                    });
                    slint::spawn_local(async move {
                        if !matches!(rx.await, Ok(Ok(()))) {
                            if let Some(app) = weak.upgrade() {
                                app.set_notes_status("신간 알림 읽음 처리 실패".into());
                            }
                        }
                    })
                    .unwrap();
                }
            }
            epoch.fetch_add(1, Ordering::Relaxed);
            ui.set_cards(Default::default());
            ui.set_busy(false);
            ui.set_loading(false);
            ui.set_message(Default::default());
            *state.borrow_mut() = Default::default();
            return;
        }
        if !commit
            && (!ui.get_opened()
                || app.get_private_mode()
                || ui.get_busy()
                || pending.borrow().is_some())
        {
            return;
        }
        let mut req = Request {
            op: op.to_string(),
            books: ui.get_books(),
            japan: ui.get_tab() == 1,
            id: id.to_string(),
            add: false,
            events: Events::new(),
            sync: app.get_server_enabled(),
        };
        {
            let data = state.borrow();
            if op == "watch" {
                let Some(row) = data.items.iter().find(|r| r.id == req.id && !req.books) else {
                    return;
                };
                req.add = !row.wished;
            }
            if op == "read" || op == "all" {
                for v in &data.items {
                    if !v.events.is_empty() && (op == "all" || v.id == req.id) {
                        req.events.insert(v.id.clone(), v.events.clone());
                    }
                }
                if req.events.is_empty() {
                    return;
                }
            }
        }
        if commit {
            let Some(original) = pending.borrow_mut().take() else {
                return;
            };
            timer.stop();
            ui.set_can_undo(false);
            req = original;
        }
        ui.set_message(Default::default());
        if root.is_none() {
            if req.books && !req.events.is_empty() {
                books_read(&ui, &mut state.borrow_mut(), &req.events);
                return;
            }
            sample(&req, &mut state.borrow_mut());
            project(&ui, &state.borrow());
            if op == "open" {
                reveal(&ui, &id);
            }
            return;
        }
        if !app.get_allow_asset_edit() {
            ui.set_message("읽기 전용 · 일정 목록에서 저장된 날짜 확인 가능".into());
            return;
        }
        if op == "all" {
            pending.replace(Some(req));
            ui.set_can_undo(true);
            ui.set_message("모두 읽음 처리".into());
            preview_read(&ui, &state.borrow());
            let weak = app.as_weak();
            timer.start(
                slint::TimerMode::SingleShot,
                std::time::Duration::from_secs(8),
                move || {
                    if let Some(app) = weak.upgrade() {
                        app.global::<ReleaseHub>()
                            .invoke_request("commit".into(), Default::default());
                    }
                },
            );
            return;
        }
        let ticket = epoch.fetch_add(1, Ordering::Relaxed) + 1;
        let generation = epoch.clone();
        let editor = writer();
        let path = root.clone();
        let state = state.clone();
        let weak = app.as_weak();
        ui.set_loading(op == "open");
        ui.set_busy(op != "sync");
        let (tx, rx) = futures_channel::oneshot::channel();
        let revalidate = op == "open" && id.is_empty() && !req.books && req.sync;
        let changed = !req.books && matches!(op.as_str(), "watch" | "sync" | "refresh");
        let quiet = op == "sync";
        std::thread::spawn(move || {
            #[cfg(feature = "home-account")]
            let result = crate::asset_actions::editing::editor(path, editor)
                .and_then(|ed| load(&ed, req, || generation.load(Ordering::Relaxed) == ticket));
            #[cfg(not(feature = "home-account"))]
            let result: Result<Update, &str> = {
                let _ = (editor, path, generation);
                Err("PC 계정 기능 사용 불가")
            };
            let _ = tx.send(result);
        });
        let generation = epoch.clone();
        slint::spawn_local(async move {
            let result = rx.await.unwrap_or(Err("일정 읽기 실패"));
            let Some(app) = weak.upgrade() else {
                return;
            };
            // A watch edit may finish after its page was dismissed.
            if changed && app.get_home_open() && !app.get_private_mode() {
                app.invoke_refresh_home_plan();
            }
            let ui = app.global::<ReleaseHub>();
            if generation.load(Ordering::Relaxed) != ticket
                || !ui.get_opened()
                || app.get_private_mode()
                || (quiet && ui.get_inspecting())
            {
                return;
            }
            ui.set_loading(false);
            ui.set_busy(false);
            match result {
                Ok(Update::BooksRead(events)) => books_read(&ui, &mut state.borrow_mut(), &events),
                Ok(Update::Snapshot(mut data, msg)) => {
                    if op == "read" || commit {
                        let old = state.borrow();
                        let order: HashMap<_, _> = old
                            .items
                            .iter()
                            .enumerate()
                            .map(|(i, v)| ((&v.id, v.tab), i))
                            .collect();
                        data.items.sort_by_key(|v| {
                            order.get(&(&v.id, v.tab)).copied().unwrap_or(usize::MAX)
                        });
                    }
                    ui.set_message(
                        if msg.is_empty() {
                            data.warning.as_str()
                        } else {
                            &msg
                        }
                        .into(),
                    );
                    *state.borrow_mut() = data;
                    project(&ui, &state.borrow());
                    if op == "open" {
                        reveal(&ui, &id);
                    }
                    if revalidate {
                        ui.invoke_request("sync".into(), Default::default());
                    }
                }
                Err(e) => {
                    if commit {
                        project(&ui, &state.borrow());
                    }
                    ui.set_message(e.into());
                }
            }
        })
        .unwrap();
    });
}

// Limit concurrent CDN requests and drop work for old viewports before decoding.
fn bind_art(app: &Trial, root: Option<PathBuf>, state: Rc<RefCell<Data>>) {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let view = Arc::new(AtomicUsize::new(0));
    let previous = RefCell::new(0..0);
    let weak = app.as_weak();
    app.global::<ReleaseHub>().on_range(move |start, end| {
        let stamp = view.fetch_add(1, Ordering::Relaxed) + 1;
        let app = weak.unwrap();
        let ui = app.global::<ReleaseHub>();
        if !ui.get_opened() || app.get_private_mode() {
            return;
        }
        let cards = ui.get_cards();
        let books = ui.get_books();
        let data = state.borrow();
        let window = start.max(0) as usize..(end.max(0) as usize).min(cards.row_count());
        // Retain a small margin above and below the viewport without keeping every
        // poster decoded for the lifetime of a six-month calendar.
        let keep = window.start.saturating_sub(16)..(window.end + 16).min(cards.row_count());
        for i in previous.replace(keep.clone()) {
            if !keep.contains(&i) {
                if let Some(mut row) = cards.row_data(i).filter(|c| c.cover.size().width > 0) {
                    row.cover = Image::default();
                    cards.set_row_data(i, row);
                }
            }
        }
        for i in window {
            let Some(card) = cards.row_data(i) else {
                continue;
            };
            if card.cover.size().width > 0 {
                continue;
            }
            let Some(item) = data.items.get(card.source_index as usize) else {
                continue;
            };
            let (id, key, provider) = (item.id.clone(), item.art.clone(), item.provider.clone());
            let root = root.clone();
            let view = view.clone();
            let weak = app.as_weak();
            pool.spawn(move || {
                if view.load(Ordering::Relaxed) != stamp {
                    return;
                }
                let image = if books || root.is_none() {
                    works::decode(root.as_deref(), &id, 180)
                } else {
                    #[cfg(feature = "home-account")]
                    {
                        app_lib::library::MemoEditor::pc_release_cover(&provider, &key)
                            .and_then(|b| works::decode_image(&b, 300, false))
                    }
                    #[cfg(not(feature = "home-account"))]
                    {
                        let _ = (provider, key);
                        None
                    }
                };
                let Some(image) = image else {
                    return;
                };
                let _ = weak.upgrade_in_event_loop(move |app| {
                    if app.get_private_mode() || view.load(Ordering::Relaxed) != stamp {
                        return;
                    }
                    let cards = app.global::<ReleaseHub>().get_cards();
                    if let Some(mut row) = cards.row_data(i).filter(|c| c.id.as_str() == id) {
                        row.cover = Image::from_rgba8(image);
                        cards.set_row_data(i, row);
                    }
                });
            });
        }
    });
}
