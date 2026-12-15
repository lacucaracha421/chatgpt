//! Calendar navigation uses local dates, just like the gallery's date headings.
//! Counts cover the entire eligible library. Only the selected day's first
//! nine thumbnails are decoded; opening a tile resolves its ID again on load.
use super::releases::Schedule;
use super::{calendar, layout::Images, library, loader, DayPreview, HomeAction, MonthView, Trial};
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
        Images::Catalog(Arc::new(library::page(path, &q)?.items))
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
    selected: NaiveDate,
    dates: Dates,
    releases: Schedule,
    keys: Vec<String>,
    version: Arc<AtomicUsize>,
}
impl State {
    fn view(&self) -> MonthView {
        let date = self.selected;
        let days = calendar::grid(date, self.today, &self.dates, &self.releases);
        // Store prefix counts, not pixels. The agenda owns row dimensions
        // and can reveal the selected day without laying out every release.
        let mut extra = 0;
        let events: Vec<_> = days
            .iter()
            .filter(|d| {
                d.in_month
                    && (d.today || d.count > 0 || d.release_count > 0 || !d.holiday.is_empty())
            })
            .cloned()
            .map(|mut day| {
                day.agenda_extra = extra;
                extra += (day.release_count - 1).max(0);
                day
            })
            .collect();
        let monthly = days.iter().filter(|d| d.in_month).map(|d| d.count).sum();
        let heading = format!("{}년 {}월", date.year(), date.month());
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
            year: date.year(),
            month: date.month() as i32,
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
            releases: self.releases.day(date),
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

fn render(app: &Trial, state: &Rc<RefCell<State>>) {
    let mut data = state.borrow_mut();
    let version = data.version.clone();
    let ticket = version.fetch_add(1, Ordering::Relaxed) + 1;
    data.keys.clear();
    let view = data.view();
    let load = view.count > 0;
    app.set_month_view(view);
    app.set_home_previews(Default::default());
    app.set_day_failed(false);
    app.set_day_loading(load);
    if !load {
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
            if !visible(&app) || version.load(Ordering::Relaxed) != ticket {
                return;
            }
            match result {
                Ok(Ok(rows)) => {
                    let mut data = state.borrow_mut();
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
                _ => app.set_day_failed(true),
            }
            app.set_day_loading(false);
        })
        .unwrap();
    });
}

fn refresh(app: &Trial, state: &Rc<RefCell<State>>) {
    let mut data = state.borrow_mut();
    let ticket = data.version.fetch_add(1, Ordering::Relaxed) + 1;
    data.keys.clear();
    data.dates.clear();
    data.releases = Schedule::default();
    app.set_release_rows(Default::default());
    app.set_releases_failed(false);
    app.set_home_previews(Default::default());
    app.set_month_view(Default::default());
    app.set_home_failed(false);
    app.set_day_failed(false);
    app.set_day_loading(false);
    app.set_home_loading(visible(app));
    if !visible(app) {
        return;
    }
    if data.root.is_some() {
        data.today = Local::now().date_naive();
    }
    app.set_month_view(data.view());
    let Some(root) = data.root.clone() else {
        data.dates = sample_counts();
        data.releases = Schedule::load(None).unwrap();
        drop(data);
        app.set_home_loading(false);
        render(app, state);
        return;
    };
    let state = state.clone();
    let weak = app.as_weak();
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send((library::saved_days(&root), Schedule::load(Some(&root))));
    });
    slint::spawn_local(async move {
        let result = rx.await;
        let Some(app) = weak.upgrade() else {
            return;
        };
        let mut data = state.borrow_mut();
        if !visible(&app) || data.version.load(Ordering::Relaxed) != ticket {
            return;
        }
        app.set_home_loading(false);
        match result {
            Ok((Ok(mut saved), releases)) => {
                app.set_releases_failed(releases.is_err());
                data.releases = releases.unwrap_or_default();
                let today = data.today;
                saved.retain(|date, _| *date <= today);
                data.dates = saved;
                drop(data);
                render(&app, &state);
            }
            _ => app.set_home_failed(true),
        }
    })
    .unwrap();
}

pub fn attach(app: &Trial, root: Option<PathBuf>, fixture: Option<PathBuf>) {
    let today = if root.is_some() {
        Local::now().date_naive()
    } else {
        calendar::sample_date(0)
    };
    let state = Rc::new(RefCell::new(State {
        root,
        fixture,
        today,
        selected: today,
        dates: Dates::new(),
        releases: Schedule::default(),
        keys: Vec::new(),
        version: Default::default(),
    }));
    let weak = app.as_weak();
    let browser_state = state.clone();
    app.on_browse_releases(move |index, period, kind| {
        let app = weak.unwrap();
        let rows = if visible(&app) && index >= -1 && !app.get_home_loading() {
            let data = browser_state.borrow();
            data.releases
                .list(data.today, data.selected, index, period, kind.as_str())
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
            if let Ok(date) = value.parse::<NaiveDate>() {
                state.borrow_mut().selected = date;
            }
            refresh(&app, &state);
            return;
        }
        if !visible(&app) {
            return;
        }
        let mut data = state.borrow_mut();
        let current = data.selected;
        let date = match action {
            Choose | Open => value.parse().ok(),
            Today => Some(if data.root.is_some() {
                Local::now().date_naive()
            } else {
                data.today
            }),
            Days => current.checked_add_signed(TimeDelta::days(amount.into())),
            Months => Some(calendar::shift(current, amount)),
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
        data.selected = date;
        if action == Today {
            data.today = date;
        }
        if app.get_home_loading() || app.get_home_failed() {
            app.set_month_view(data.view());
            return;
        }
        drop(data);
        render(&app, &state);
    });
}
