//! Calendar navigation uses local dates, just like the gallery's date headings.
//! Counts cover the entire eligible library. Only the selected day's first
//! nine thumbnails are decoded; opening a tile resolves its ID again on load.
use super::{calendar, layout::Images, library, loader, DayPreview, HomeAction, MonthView, Trial};
use super::{home_notes::Notes, releases::Schedule, AttentionRow};
use chrono::{Datelike, Local, NaiveDate, TimeDelta};
use slint::{ComponentHandle, Image, Model, ModelRc, Timer, VecModel};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    ops::Bound::{Excluded, Unbounded},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

#[path = "board.rs"]
pub(crate) mod board;
mod editor;
mod plan;
#[cfg(feature = "home-account")]
pub(crate) mod vault;

type Dates = BTreeMap<NaiveDate, i32>;
type Covers = Vec<(String, String, slint::SharedPixelBuffer<slint::Rgb8Pixel>)>;
fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(rows)))
}

pub fn sample_saved(id: usize) -> bool {
    !matches!(id, 2 | 4)
}
pub(super) fn sample_counts() -> Dates {
    let mut dates = Dates::new();
    for id in (0..1008).filter(|&id| sample_saved(id)) {
        *dates.entry(calendar::sample_date(id)).or_default() += 1;
    }
    dates
}

fn previews(
    root: Option<&Path>,
    fixture: Option<&Path>,
    date: NaiveDate,
    valid: impl Fn() -> bool,
) -> Result<Covers, String> {
    let page = if let Some(path) = root {
        let q = library::Query {
            area: 4,
            group_id: date.to_string(),
            ..Default::default()
        };
        Images::catalog(library::page(path, &q)?.items)
    } else {
        Images::Sample(Arc::new(
            (0..1008)
                .filter(|&id| sample_saved(id) && calendar::sample_date(id) == date)
                .collect(),
        ))
    };
    let mut rows = Vec::new();
    for index in 0..9 {
        if !valid() {
            break;
        }
        let Some((key, title)) = (match &page {
            Images::Sample(ids) => ids
                .get(index)
                .map(|id| (id.to_string(), format!("장면 {:04}", id + 1))),
            Images::Catalog(items) => items
                .read()
                .unwrap()
                .get(index)
                .map(|item| (item.id.clone(), item.title.clone())),
        }) else {
            break;
        };
        if let Ok(rgb) = loader::decode(fixture, &page, index, false) {
            rows.push((key, title, rgb));
        }
    }
    if rows.is_empty() {
        return Err("No previews".into());
    }
    Ok(rows)
}

struct State {
    root: Option<PathBuf>,
    fixture: Option<PathBuf>,
    today: NaiveDate,
    shown: NaiveDate,
    selected: NaiveDate,
    notes: Notes,
    scratch: Option<Notes>,
    account_epoch: usize,
    edit: editor::Session,
    asset_writer: Rc<RefCell<Option<Arc<super::home_notes::Editor>>>>,
    board: board::Session,
    // Snapshot reads and selected-day previews have independent lifetimes.
    loaded: bool,
    reading: bool,
    snapshot_epoch: usize,
    dates: Dates,
    releases: Schedule,
    plan: plan::Plan,
    pack_date: Option<NaiveDate>,
    preview_date: Option<NaiveDate>,
    keys: Vec<String>,
    version: Arc<AtomicUsize>,
}
impl State {
    fn view(&self) -> MonthView {
        let date = self.selected;
        let releases = self.releases.home(&self.plan.wishes);
        let mut days = calendar::grid(self.shown, self.today, &self.dates, &releases);
        for day in &mut days {
            if let Some(note) = self.notes.days.get(day.date.as_str()) {
                let first = note.trim().lines().next().unwrap_or_default();
                day.has_memo = !first.is_empty();
                day.memo_title = first.into();
            }
            day.payments = payment_rows(&self.notes, day.date.as_str());
        }
        // Store prefix counts, not pixels. The agenda owns row dimensions
        // and can reveal the selected day without laying out every release.
        let mut extra = 0;
        let events: Vec<_> = days
            .iter()
            .filter(|d| {
                d.in_month
                    && (d.has_memo
                        || d.payments.row_count() > 0
                        || d.release_count > 0
                        || !d.holiday.is_empty())
            })
            .cloned()
            .map(|mut day| {
                day.agenda_extra = extra;
                extra +=
                    (day.release_count + i32::from(day.has_memo) + day.payments.row_count() as i32
                        - 1)
                    .max(0);
                day
            })
            .collect();
        let monthly = days.iter().filter(|d| d.in_month).map(|d| d.count).sum();
        let heading = format!("{}년 {}월", self.shown.year(), self.shown.month());
        let selected_slot = (date - calendar::grid_start(self.shown)).num_days() as i32;
        let recent = self
            .dates
            .iter()
            .rev()
            .take(12)
            .map(|(date, count)| super::CalendarDay {
                date: date.to_string().into(),
                count: *count,
                today: *date == self.today,
                ..Default::default()
            })
            .collect();
        MonthView {
            date: date.to_string().into(),
            heading: heading.into(),
            selected_slot,
            year: self.shown.year(),
            month: self.shown.month() as i32,
            title: format!("{}월 {}일", date.month(), date.day()).into(),
            weekday: calendar::weekday(date).into(),
            holiday: calendar::holiday(date).into(),
            count: self.dates.get(&date).copied().unwrap_or_default(),
            selected_event: events
                .iter()
                .position(|d| d.date == date.to_string().as_str())
                .map_or(-1, |i| i as i32),
            monthly,
            today: self.today.to_string().into(),
            releases: releases.day(date),
            days: model(days),
            events: model(events),
            recent: model(recent),
            can_previous: self.dates.range(..date).next_back().is_some(),
            can_next: self
                .dates
                .range((Excluded(date), Unbounded))
                .next()
                .is_some(),
        }
    }
}

fn visible(app: &Trial) -> bool {
    app.get_home_open() && !app.get_private_mode()
}

fn account_tasks(app: &Trial, data: &State) {
    let local = app.get_local_task_count() as usize;
    let mut items: Vec<_> = app.get_attention().iter().take(local).collect();
    let mut messages: Vec<_> = app.get_task_messages().iter().take(local).collect();
    for (title, tasks) in &data.notes.tasks {
        let label = if title.trim().is_empty() {
            "할 일"
        } else {
            title.as_str()
        };
        items.push(AttentionRow {
            label: label.into(),
            count: tasks.len().to_string().into(),
            detail: format!("남은 항목 {}개", tasks.len()).into(),
        });
        messages.push(
            tasks
                .iter()
                .map(|v| format!("•  {v}"))
                .collect::<Vec<_>>()
                .join("\n")
                .into(),
        );
    }
    app.set_attention(model(items));
    app.set_task_messages(model(messages));
}

fn ledger_rows(rows: Vec<super::home_notes::Payment>) -> ModelRc<AttentionRow> {
    model(
        rows.into_iter()
            .map(|row| {
                let (name, tag) = row.label.split_once('\n').unwrap_or((&row.label, ""));
                AttentionRow {
                    label: name.into(),
                    detail: tag.into(),
                    count: row.detail.into(),
                }
            })
            .collect(),
    )
}

// Unpaid charges of the current month, shown inside the folded ledger.
fn month_payments(data: &State) -> ModelRc<AttentionRow> {
    let prefix = data.today.format("%Y-%m").to_string();
    model(
        data.notes
            .payments
            .iter()
            .filter(|(date, _)| date.starts_with(&prefix))
            .flat_map(|(date, rows)| {
                let day = date[8..].trim_start_matches('0');
                rows.iter().map(move |row| AttentionRow {
                    label: row.label.as_str().into(),
                    detail: format!("{}월 {day}일", data.today.month()).into(),
                    count: row.detail.as_str().into(),
                })
            })
            .collect(),
    )
}

fn payment_rows(notes: &Notes, date: &str) -> ModelRc<AttentionRow> {
    let Some(items) = notes.payments.get(date) else {
        return Default::default();
    };
    model(
        items
            .iter()
            .map(|item| AttentionRow {
                label: item.label.as_str().into(),
                detail: item.detail.as_str().into(),
                ..Default::default()
            })
            .collect(),
    )
}

fn present(app: &Trial, data: &mut State) {
    // Connected edits supersede the read-only projection, including deletion of the last ledger.
    let ledger = if data.scratch.is_some() || data.root.is_none() {
        &data.notes.ledger
    } else {
        &data.plan.ledger
    };
    data.notes.payments = super::home_ledger::payments(ledger, data.today, data.shown);
    let detail = super::home_ledger::detail(ledger, data.today, data.selected, false);
    app.set_month_payments(month_payments(data));
    if data.scratch.is_some() {
        account_tasks(app, data);
    }
    app.set_entries(ledger_rows(detail.entries));
    app.set_subscriptions(ledger_rows(detail.subscriptions));
    app.set_ledger_month(format!("{}월", data.selected.month()).into());
    app.set_income(detail.income.into());
    app.set_expense(detail.expense.into());
    let date = data.selected.to_string();
    app.set_day_memo(data.notes.days.get(&date).map_or("", String::as_str).into());
    let quick = data
        .notes
        .board
        .iter()
        .filter(|n| {
            n["type"] == "text"
                && n["deleted"] != true
                && n["title"].as_str().is_some_and(|t| t.trim() == "빠른 메모")
        })
        .min_by_key(|n| (n["createdAt"].as_str(), n["id"].as_str()));
    app.global::<crate::Board>().set_quick_conflict(
        quick
            .filter(|n| n["readOnly"] == true)
            .and_then(|n| n["id"].as_str())
            .unwrap_or_default()
            .into(),
    );
    app.set_quick_memo(data.notes.quick.as_str().into());
    app.set_payments(payment_rows(&data.notes, &date));
    app.set_month_view(data.view());
    super::home_covers::load(app, data.root.as_deref());
}

#[cfg(feature = "home-account")]
fn prepare_reviews(app: &Trial, state: &Rc<RefCell<State>>) {
    let data = state.borrow();
    if !visible(app) || !app.get_allow_asset_edit() || app.get_safe_only() || data.reading {
        return;
    }
    let Some(editor) = data
        .edit
        .writer
        .clone()
        .or_else(|| data.asset_writer.borrow().clone())
    else {
        return;
    };
    let epoch = data.snapshot_epoch;
    let state = state.clone();
    let weak = app.as_weak();
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let reviews = editor.reviews.read(&editor, false);
        let suggestions = editor
            .inner
            .organizer("suggest", &serde_json::json!({"series": ""}))
            .ok()
            .and_then(|v| v.as_array().map(Vec::len));
        let (count, partial) = match reviews {
            Ok((rows, warning)) => (
                rows.iter().filter(|r| r["rank"] != 3).count(),
                !warning.is_empty(),
            ),
            Err(_) => (0, true),
        };
        let _ = tx.send((
            count,
            suggestions.unwrap_or(0),
            partial || suggestions.is_none(),
        ));
    });
    slint::spawn_local(async move {
        let Ok((count, suggestions, partial)) = rx.await else {
            return;
        };
        let Some(app) = weak.upgrade() else { return };
        let data = state.borrow();
        if data.snapshot_epoch != epoch || data.reading {
            return;
        }
        review_count(&app, count as i32, suggestions as i32, partial);
    })
    .unwrap();
}

fn local_tasks(app: &Trial, skip: &[&str]) -> Vec<library::attention::Task> {
    let n = app.get_local_task_count() as usize;
    app.get_attention()
        .iter()
        .zip(app.get_task_messages().iter())
        .take(n)
        .filter(|(r, _)| !skip.contains(&r.label.as_str()))
        .map(|(r, m)| {
            (
                r.label.to_string(),
                r.detail.to_string(),
                r.count.to_string(),
                m.to_string(),
            )
        })
        .collect()
}

fn show_queues(app: &Trial, plan: &plan::Plan) {
    if !visible(app) || app.get_task_index() >= 0 || !app.get_library() {
        return;
    }
    let mut local = local_tasks(app, &["처리 대기", "AV 품번"]);
    local.extend(
        plan.queues
            .iter()
            .filter(|r| r.0 != "AV 품번" || !app.get_safe_only())
            .cloned(),
    );
    attention(app, Ok(local));
}

pub(crate) fn review_count(app: &Trial, photos: i32, proposals: i32, partial: bool) {
    if !visible(app) || app.get_safe_only() || app.get_task_index() >= 0 {
        return;
    }
    let mut local = local_tasks(app, &["확인"]);
    let count = photos + proposals;
    app.set_review_proposals_only(photos == 0 && proposals > 0);
    if count > 0 || partial {
        local.insert(
            0,
            (
                "확인".into(),
                if proposals > 0 && photos > 0 {
                    format!("자동 분류 {photos}건 · 새 캐릭터 제안 {proposals}명")
                } else if proposals > 0 {
                    format!("새 캐릭터 제안 {proposals}명")
                } else if partial {
                    "일부 항목 읽기 실패".into()
                } else {
                    String::new()
                },
                if partial && count == 0 {
                    "–".into()
                } else {
                    count.to_string()
                },
                String::new(),
            ),
        );
    }
    attention(app, Ok(local));
}

fn attention(app: &Trial, result: Result<Vec<(String, String, String, String)>, String>) {
    let rows = result.unwrap_or_else(|_| {
        vec![(
            "오늘 할 것".into(),
            "목록 불러오기 실패".into(),
            String::new(),
            "홈 다시 열기 필요".into(),
        )]
    });
    let mut rows = rows;
    if app.get_allow_asset_edit() && !app.get_safe_only() {
        rows.sort_by_key(|r| r.0 != "확인");
    }
    let (mut items, mut messages): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .map(|(label, detail, count, body)| {
            (
                AttentionRow {
                    label: label.into(),
                    detail: detail.into(),
                    count: count.into(),
                },
                slint::SharedString::from(body),
            )
        })
        .unzip();
    // The user can open account notes while the local calendar is loading.
    let previous = app.get_local_task_count() as usize;
    app.set_local_task_count(items.len() as i32);
    items.extend(app.get_attention().iter().skip(previous));
    messages.extend(app.get_task_messages().iter().skip(previous));
    app.set_attention(model(items));
    app.set_task_messages(model(messages));
}

fn render(app: &Trial, state: &Rc<RefCell<State>>, revalidate: bool) {
    let mut data = state.borrow_mut();
    let version = data.version.clone();
    let ticket = version.fetch_add(1, Ordering::Relaxed) + 1;
    // The pack print follows the newest saved day, independent of calendar navigation.
    let latest = data
        .dates
        .keys()
        .next_back()
        .copied()
        .filter(|_| !app.get_safe_only());
    let load = data.dates.contains_key(&data.selected);
    let keep = load && data.preview_date == Some(data.selected);
    if !keep {
        data.preview_date = None;
        data.keys.clear();
        app.set_home_previews(Default::default());
    }
    if data.pack_date != latest {
        data.pack_date = latest;
        if let Some(day) = latest {
            let root = data.root.clone();
            let fixture = data.fixture.clone();
            let weak = app.as_weak();
            let state = state.clone();
            let (tx, rx) = futures_channel::oneshot::channel();
            std::thread::spawn(move || {
                use super::home_album::cover;
                if let Ok(rows) = previews(root.as_deref(), fixture.as_deref(), day, || true) {
                    let photos = rows
                        .iter()
                        .take(7)
                        .map(|(_, _, image)| Some(cover::Art::Thumbnail(image)))
                        .collect::<Vec<_>>();
                    let _ = tx.send(cover::compose(&photos, 160));
                }
            });
            slint::spawn_local(async move {
                let result = rx.await;
                let Some(app) = weak.upgrade() else { return };
                if state.borrow().pack_date == Some(day)
                    && !app.get_private_mode()
                    && !app.get_safe_only()
                {
                    if let Ok(art) = result {
                        app.set_home_pack_art(Image::from_rgba8(art));
                    } else {
                        state.borrow_mut().pack_date = None;
                    }
                }
            })
            .unwrap();
        } else {
            app.set_home_pack_art(Default::default());
        }
    }
    present(app, &mut data);
    app.set_day_failed(false);
    app.set_day_loading(load && !keep);
    if !load || (keep && !revalidate) {
        return;
    }
    let date = data.selected;
    let root = data.root.clone();
    let fixture = data.fixture.clone();
    let weak = app.as_weak();
    let state = state.clone();
    Timer::single_shot(Duration::from_millis(65), move || {
        if version.load(Ordering::Relaxed) != ticket {
            return;
        }
        let (tx, rx) = futures_channel::oneshot::channel();
        let guard = version.clone();
        std::thread::spawn(move || {
            let result = previews(root.as_deref(), fixture.as_deref(), date, || {
                guard.load(Ordering::Relaxed) == ticket
            });
            let _ = tx.send(result);
        });
        slint::spawn_local(async move {
            let result = rx.await;
            let Some(app) = weak.upgrade() else {
                return;
            };
            if app.get_private_mode() || version.load(Ordering::Relaxed) != ticket {
                return;
            }
            match result {
                Ok(Ok(rows)) => {
                    let mut data = state.borrow_mut();
                    data.preview_date = Some(date);
                    data.keys.clear();
                    let rows = rows
                        .into_iter()
                        .map(|(key, title, rgb)| {
                            data.keys.push(key);
                            DayPreview {
                                title: title.into(),
                                cover: Image::from_rgb8(rgb),
                            }
                        })
                        .collect();
                    app.set_home_previews(model(rows));
                }
                _ => {
                    let mut data = state.borrow_mut();
                    data.preview_date = None;
                    data.keys.clear();
                    app.set_home_previews(Default::default());
                    app.set_day_failed(true);
                }
            }
            app.set_day_loading(false);
        })
        .unwrap();
    });
}

fn clear_account(app: &Trial, data: &mut State) {
    data.account_epoch += 1;
    data.board.waiting = false;
    data.edit = Default::default();
    app.set_notes_writable(false);
    app.set_notes_origin(Default::default());
    app.set_confirm_sync(false);
    app.set_notes_connected(false);
    app.set_notes_loading(false);
    app.set_notes_status(Default::default());
    if let Some(scratch) = data.scratch.take() {
        data.notes = scratch;
        let local = app.get_local_task_count() as usize;
        app.set_attention(model(app.get_attention().iter().take(local).collect()));
        app.set_task_messages(model(app.get_task_messages().iter().take(local).collect()));
        if !app.get_private_mode() {
            present(app, data);
        }
    }
}

fn refresh(app: &Trial, state: &Rc<RefCell<State>>) {
    let mut data = state.borrow_mut();
    app.set_release_rows(Default::default());
    if !visible(app)
        && !app.get_board_open()
        && !app.get_memo_pending()
        && (app.get_private_mode() || !data.edit.active())
    {
        clear_account(app, &mut data);
    }
    if app.get_private_mode() {
        app.global::<crate::HomeDiscovery>().invoke_refresh();
        data.version.fetch_add(1, Ordering::Relaxed);
        data.snapshot_epoch += 1;
        data.reading = false;
        data.loaded = false;
        data.preview_date = None;
        data.keys.clear();
        data.dates.clear();
        data.pack_date = None;
        data.releases = Schedule::default();
        data.plan.clear();
        data.notes.payments.clear();
        app.set_home_pack_art(Default::default());
        app.set_home_previews(Default::default());
        app.set_month_view(Default::default());
        super::home_covers::load(app, data.root.as_deref());
        app.set_quick_memo(Default::default());
        app.set_day_memo(Default::default());
        app.set_entries(Default::default());
        app.set_subscriptions(Default::default());
        app.set_month_payments(Default::default());
        app.set_income(Default::default());
        app.set_expense(Default::default());
        app.set_payments(Default::default());
        app.set_local_task_count(0);
        app.set_attention(Default::default());
        app.set_task_messages(Default::default());
        app.set_releases_failed(false);
        app.set_home_failed(false);
        app.set_day_failed(false);
        app.set_day_loading(false);
        app.set_home_loading(false);
        return;
    }
    if !app.get_home_open() {
        if !data.loaded {
            drop(data);
            read_snapshot(app, state);
        }
        return;
    }
    if data.root.is_some() {
        data.today = Local::now().date_naive();
    } else if !data.loaded {
        attention(app, library::attention::read(None));
        data.dates = sample_counts();
        data.releases = Schedule::load(None).unwrap();
        data.plan.wishes = crate::release_hub::sample_wishes(data.today);
        data.loaded = true;
    }
    app.set_home_failed(false);
    app.set_home_loading(!data.loaded);
    if data.loaded {
        drop(data);
        render(app, state, false);
    } else {
        present(app, &mut data);
        drop(data);
    }
    read_snapshot(app, state);
    app.invoke_refresh_home_plan();
    app.global::<crate::HomeDiscovery>().invoke_refresh();
}

// Warm only local data. Account access still requires an explicit user action.
// An ordinary tab change can reuse a pending read, even after changing dates.
fn read_snapshot(app: &Trial, state: &Rc<RefCell<State>>) {
    let mut data = state.borrow_mut();
    if data.reading || app.get_private_mode() {
        return;
    }
    let Some(root) = data.root.clone() else {
        return;
    };
    data.reading = true;
    data.snapshot_epoch += 1;
    let epoch = data.snapshot_epoch;
    let state = state.clone();
    let weak = app.as_weak();
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send((
            library::saved_days(&root),
            Schedule::load(Some(&root)),
            library::attention::read(Some(&root)),
        ));
    });
    slint::spawn_local(async move {
        let result = rx.await;
        let Some(app) = weak.upgrade() else {
            return;
        };
        let mut data = state.borrow_mut();
        if app.get_private_mode() || data.snapshot_epoch != epoch {
            return;
        }
        data.reading = false;
        app.set_home_loading(false);
        match result {
            Ok((Ok(mut saved), releases, tasks)) => {
                // Keep the open review's row index stable.
                if app.get_task_index() < 0 {
                    // The snapshot only counts photo pairs. Keep the last combined row
                    // until prepare_reviews has refreshed both photos and proposals.
                    let mut tasks = tasks;
                    if app.get_allow_asset_edit() && !app.get_safe_only() {
                        if let Some(last) =
                            local_tasks(&app, &[]).into_iter().find(|r| r.0 == "확인")
                        {
                            if let Ok(rows) = &mut tasks {
                                rows.retain(|r| r.0 != "확인");
                                rows.insert(0, last);
                            }
                        }
                    }
                    attention(&app, tasks);
                    show_queues(&app, &data.plan);
                }
                app.set_releases_failed(releases.is_err());
                if let Ok(releases) = releases {
                    data.releases = releases;
                }
                saved.retain(|date, _| *date <= data.today);
                data.dates = saved;
                data.loaded = true;
                if visible(&app) {
                    drop(data);
                    render(&app, &state, true);
                    #[cfg(feature = "home-account")]
                    prepare_reviews(&app, &state);
                }
            }
            _ if !data.loaded && visible(&app) => app.set_home_failed(true),
            _ => {}
        }
    })
    .unwrap();
}

pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    fixture: Option<PathBuf>,
    references: crate::gallery::References,
    writer: Option<Arc<super::home_notes::Editor>>,
) {
    super::home_album::attach(app, root.clone());
    super::home_review::attach(app, root.clone());
    super::home_picks::attach(app, root.clone());
    let today = if root.is_some() {
        Local::now().date_naive()
    } else {
        calendar::sample_date(0)
    };
    let asset_writer = Rc::new(RefCell::new(writer));
    let state = Rc::new(RefCell::new(State {
        notes: Notes::new(root.is_none()),
        scratch: None,
        account_epoch: 0,
        edit: Default::default(),
        asset_writer: asset_writer.clone(),
        board: Default::default(),
        root,
        fixture,
        today,
        shown: today.with_day(1).unwrap(),
        selected: today,
        loaded: false,
        reading: false,
        snapshot_epoch: 0,
        dates: Dates::new(),
        releases: Schedule::default(),
        plan: plan::Plan::default(),
        pack_date: None,
        preview_date: None,
        keys: Vec::new(),
        version: Default::default(),
    }));
    #[cfg(feature = "home-account")]
    {
        let weak = app.as_weak();
        let state = state.clone();
        app.global::<crate::Organizer>()
            .on_prepare_reviews(move || {
                if let Some(app) = weak.upgrade() {
                    prepare_reviews(&app, &state);
                }
            });
    }
    read_snapshot(app, &state);
    let weak = app.as_weak();
    let plan_state = state.clone();
    app.on_refresh_home_plan(move || plan::read(&weak.unwrap(), &plan_state));
    editor::attach(app, &state);
    board::attach(app, &state);
    let shared = state.clone();
    crate::asset_actions::attach(
        app,
        state.borrow().root.clone(),
        references,
        move || shared.borrow().edit.writer.clone(),
        asset_writer,
    );
    let weak = app.as_weak();
    app.on_toggle_amounts(move || {
        let app = weak.unwrap();
        app.set_amounts_hidden(!app.get_amounts_hidden());
    });
    let weak = app.as_weak();
    let browser_state = state.clone();
    app.on_browse_releases(move |index, period, kind| {
        let app = weak.unwrap();
        let rows = if visible(&app) && index >= -1 && !app.get_home_loading() {
            let data = browser_state.borrow();
            data.releases.home(&data.plan.wishes).list(
                data.today,
                data.selected,
                index,
                period,
                kind.as_str(),
            )
        } else {
            Default::default()
        };
        let cursor = if index >= 0 {
            let view = app.get_month_view();
            let current = view.releases.row_data(index as usize);
            rows.iter()
                .position(|r| {
                    current
                        .as_ref()
                        .is_some_and(|c| r.date == c.date && r.detail == c.detail)
                })
                .unwrap_or_default()
        } else {
            0
        };
        app.set_release_cursor(cursor as i32);
        app.set_release_rows(rows);
    });
    let weak = app.as_weak();
    app.on_home_action(move |action, value, amount| {
        use HomeAction::*;
        let app = weak.unwrap();
        if action == Refresh {
            if !visible(&app) && !app.get_board_open() {
                editor::finish(&app, &state);
            }
            if let Ok(date) = value.parse::<NaiveDate>() {
                let mut data = state.borrow_mut();
                // Returning from a saved-day gallery keeps its original grid.
                if data.selected != date {
                    data.selected = date;
                    data.shown = date.with_day(1).unwrap();
                }
            }
            refresh(&app, &state);
            return;
        }
        if !visible(&app) {
            return;
        }
        editor::finish(&app, &state);
        let mut data = state.borrow_mut();
        let current = data.selected;
        let date = match action {
            Choose | Cell | Open => value.parse().ok(),
            Today => Some(if data.root.is_some() {
                Local::now().date_naive()
            } else {
                data.today
            }),
            Days => current.checked_add_signed(TimeDelta::days(amount.into())),
            Months => Some(calendar::shift(data.shown, current, amount)),
            Previous | Next if amount == 1 => {
                let events = app.get_month_view().events;
                let mut dates = events
                    .iter()
                    .filter_map(|d| d.date.parse::<NaiveDate>().ok());
                if action == Previous {
                    dates.filter(|d| *d < current).last()
                } else {
                    dates.find(|d| *d > current)
                }
            }
            Previous => data
                .dates
                .range(..current)
                .next_back()
                .map(|(&date, _)| date),
            Next => data
                .dates
                .range((Excluded(current), Unbounded))
                .next()
                .map(|(&date, _)| date),
            Latest => data.dates.keys().next_back().copied(),
            Refresh => unreachable!(),
        };
        let Some(date) = date.filter(|d| (1..=9999).contains(&d.year())) else {
            return;
        };
        if action == Open {
            if !data.dates.contains_key(&date) {
                return;
            }
            let key = if amount < 0 {
                String::new()
            } else {
                let Some(key) = data.keys.get(amount as usize).filter(|_| date == current) else {
                    return;
                };
                key.clone()
            };
            data.selected = date;
            let label = format!("{}년 {}월 {}일", date.year(), date.month(), date.day());
            drop(data);
            app.invoke_open_saved(date.to_string().into(), label.into(), key.into());
            return;
        }
        let slot = (date - calendar::grid_start(data.shown)).num_days();
        let shown = if matches!(action, Cell | Days) && (0..42).contains(&slot) {
            data.shown
        } else {
            date.with_day(1).unwrap()
        };
        if current == date
            && data.shown == shown
            && (action != Today || data.today == date)
            && !app.get_day_failed()
        {
            return;
        }
        data.shown = shown;
        data.selected = date;
        if action == Today {
            data.today = date;
        }
        if app.get_home_loading() || app.get_home_failed() {
            present(&app, &mut data);
            return;
        }
        drop(data);
        render(&app, &state, false);
    });
}
