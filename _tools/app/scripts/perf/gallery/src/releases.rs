//! A single dated snapshot backs the calendar, agenda and release browser.
use super::{
    library::releases::{self, Release},
    CalendarDay, ReleaseRow,
};
use chrono::NaiveDate;
use slint::{ModelRc, VecModel};
use std::{path::Path, rc::Rc};

fn samples() -> Vec<Release> {
    [
        ("2026-09-25", "여름의 편지", "만화", "1권"),
        ("2026-10-04", "하늘 정원", "게임", ""),
        ("2026-10-09", "산책자의 지도", "영화", ""),
        ("2026-10-13", "하루의 끝", "만화", "4권"),
        ("2026-10-21", "열두 번째 역", "게임", ""),
        ("2026-10-25", "바람의 소리", "영화", ""),
        ("2026-10-28", "작은 우체국", "만화", "8권"),
        ("2026-10-29", "여름의 편지", "만화", "2권"),
        ("2026-10-31", "새벽 열차", "영화", ""),
        ("2026-10-31", "바다 건너 숲", "만화", "3권"),
        ("2026-11-02", "여름의 편지", "만화", "3권"),
        ("2026-11-04", "하루의 끝", "만화", "5권"),
        ("2026-11-20", "작은 우체국", "만화", "9권"),
    ]
    .into_iter()
    .map(|(date, title, kind, detail)| Release {
        date: date.parse().unwrap(),
        title: title.into(),
        kind: kind.into(),
        detail: detail.into(),
        work_id: title.into(),
        interest: None,
        source: if kind == "만화" {
            "한국 정발"
        } else {
            "컬렉션"
        }
        .into(),
    })
    .collect()
}

#[derive(Clone, Default)]
pub struct Schedule(Vec<Release>);

fn model(rows: impl Iterator<Item = Release>, today: Option<NaiveDate>) -> ModelRc<ReleaseRow> {
    ModelRc::from(Rc::new(VecModel::from(
        rows.map(|r| ReleaseRow {
            date: r.date.to_string().into(),
            days_until: today.map_or(-1, |day| (r.date - day).num_days() as i32),
            wished: r.interest.is_some(),
            provider: r.interest.as_ref().map_or("", |(p, _)| p.as_str()).into(),
            art: r.interest.as_ref().map_or("", |(_, k)| k.as_str()).into(),
            work_id: r.work_id.into(),
            title: r.title.into(),
            kind: r.kind.into(),
            detail: r.detail.into(),
            source: r.source.into(),
        })
        .collect::<Vec<_>>(),
    )))
}

impl Schedule {
    pub fn load(root: Option<&Path>) -> Result<Self, String> {
        let mut entries = match root {
            Some(path) => releases::read(path)?,
            None => samples(),
        };
        entries.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.title.cmp(&b.title)));
        Ok(Self(entries))
    }
    // Keep the original local rows so removing a wish restores the collection link.
    pub fn home(&self, wishes: &[Release]) -> std::borrow::Cow<'_, Self> {
        if wishes.is_empty() {
            return std::borrow::Cow::Borrowed(self);
        }
        let followed: std::collections::HashSet<_> =
            wishes.iter().map(|r| (r.date, &r.title)).collect();
        let mut entries: Vec<_> = self
            .0
            .iter()
            .filter(|r| r.kind == "만화" || !followed.contains(&(r.date, &r.title)))
            .chain(wishes)
            .cloned()
            .collect();
        entries.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.title.cmp(&b.title)));
        std::borrow::Cow::Owned(Self(entries))
    }
    pub fn into_entries(self) -> Vec<Release> {
        self.0
    }
    fn on(&self, date: NaiveDate) -> &[Release] {
        let start = self.0.partition_point(|r| r.date < date);
        let end = self.0.partition_point(|r| r.date <= date);
        &self.0[start..end]
    }
    pub fn summarize(&self, day: &mut CalendarDay, date: NaiveDate) {
        let entries = self.on(date);
        if let Some(first) = entries.first() {
            day.release_count = entries.len() as i32;
            day.release_rows = model(entries.iter().cloned(), None);
            day.release_title = first.title.as_str().into();
            day.release_kind = first.kind.as_str().into();
        }
    }
    pub fn work(&self, id: &str) -> ModelRc<ReleaseRow> {
        self.work_rows(id, None)
    }
    fn work_rows(&self, id: &str, today: Option<NaiveDate>) -> ModelRc<ReleaseRow> {
        model(self.0.iter().filter(|r| r.work_id == id).cloned(), today)
    }
    pub fn day(&self, date: NaiveDate) -> ModelRc<ReleaseRow> {
        model(self.on(date).iter().cloned(), None)
    }
    // Today and future dates come first. Within the past, show recent dates first.
    pub fn list(
        &self,
        today: NaiveDate,
        selected: NaiveDate,
        index: i32,
        period: i32,
        kind: &str,
    ) -> ModelRc<ReleaseRow> {
        let matches = |r: &&Release| kind.is_empty() || r.kind == kind;
        if index >= 0 {
            let Some(current) = self.on(selected).get(index as usize) else {
                return Default::default();
            };
            return self.work_rows(&current.work_id, Some(today));
        }
        let split = self.0.partition_point(|r| r.date < today);
        let upcoming = self.0[split..].iter().filter(|r| period != 2 && matches(r));
        let previous = self.0[..split]
            .iter()
            .rev()
            .filter(|r| period != 1 && matches(r));
        model(upcoming.chain(previous).cloned(), Some(today))
    }
}
