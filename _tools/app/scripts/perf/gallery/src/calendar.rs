//! Local calendar dates and saved-image heat for the PC Home trial.
use super::CalendarDay;
use chrono::{Datelike, Days, Months, NaiveDate, Weekday};
use std::collections::BTreeMap;

pub fn sample_date(id: usize) -> NaiveDate {
    // The generated gallery starts on Saturday and has 28 images per day.
    NaiveDate::from_ymd_opt(2026, 10, 31).unwrap() - Days::new((id / 28) as u64)
}

pub fn weekday(date: NaiveDate) -> &'static str {
    [
        "일요일",
        "월요일",
        "화요일",
        "수요일",
        "목요일",
        "금요일",
        "토요일",
    ][date.weekday().num_days_from_sunday() as usize]
}

pub fn shift(date: NaiveDate, months: i32) -> NaiveDate {
    // Calendar months clamp the day to the last valid day in the target month.
    let offset = Months::new(months.unsigned_abs());
    if months < 0 {
        date.checked_sub_months(offset)
    } else {
        date.checked_add_months(offset)
    }
    .unwrap_or(date)
}

pub fn grid(
    selected: NaiveDate,
    today: NaiveDate,
    counts: &BTreeMap<NaiveDate, i32>,
    releases: &super::releases::Schedule,
) -> Vec<CalendarDay> {
    let first = selected.with_day(1).unwrap();
    let start = first - Days::new(first.weekday().num_days_from_sunday().into());
    let end = start + Days::new(41);
    let holidays: BTreeMap<_, _> = (start.year()..=end.year()).flat_map(holidays).collect();
    let mut days = Vec::with_capacity(42);
    let mut positive = Vec::new();
    for date in start.iter_days().take(42) {
        let count = if date <= today {
            counts.get(&date).copied().unwrap_or_default()
        } else {
            0
        };
        if count > 0 {
            positive.push(count);
        }
        let mut day = CalendarDay {
            date: date.to_string().into(),
            number: date.day() as i32,
            weekday: date.weekday().num_days_from_sunday() as i32,
            in_month: date.month() == selected.month(),
            today: date == today,
            count,
            heat: 0,
            holiday: holidays.get(&date).cloned().unwrap_or_default().into(),
            ..Default::default()
        };
        releases.summarize(&mut day, date);
        days.push(day);
    }
    // Match homeMonthModel.savedHeat over all six visible weeks. Ties share
    // the rank of the first occurrence and zero never enters the distribution.
    positive.sort_unstable();
    for day in days.iter_mut().filter(|d| d.count > 0) {
        let below = positive.partition_point(|&count| count < day.count);
        day.heat = 1 + (8 * below / positive.len()) as i32;
    }
    days
}

pub fn holiday(date: NaiveDate) -> String {
    holidays(date.year()).remove(&date).unwrap_or_default()
}

fn holidays(year: i32) -> BTreeMap<NaiveDate, String> {
    // Keep the dated entries in sync with src/home/koreanHolidays.ts. Do not
    // infer lunar holidays or election dates for years outside that table.
    #[derive(Clone, Copy)]
    enum Substitute {
        Never,
        Weekend,
        Sunday,
    }
    use Substitute::*;
    let mut spans = vec![
        (1, 1, 1, "신정", Never),
        (3, 1, 1, "삼일절", Weekend),
        (5, 5, 5, "어린이날", Weekend),
        (6, 6, 6, "현충일", Never),
        (8, 15, 15, "광복절", Weekend),
        (10, 3, 3, "개천절", Weekend),
        (10, 9, 9, "한글날", Weekend),
        (12, 25, 25, "성탄절", Weekend),
    ];
    match year {
        2026 => spans.extend([
            (2, 16, 18, "설날", Sunday),
            (5, 24, 24, "부처님오신날", Weekend),
            (6, 3, 3, "전국동시지방선거", Never),
            (9, 24, 26, "추석", Sunday),
        ]),
        2027 => spans.extend([
            (2, 5, 7, "설날", Sunday),
            (5, 13, 13, "부처님오신날", Weekend),
            (9, 14, 16, "추석", Sunday),
        ]),
        _ => {}
    }
    spans.sort_by_key(|&(month, start, ..)| (month, start));
    let date = |month, day| NaiveDate::from_ymd_opt(year, month, day).unwrap();
    let mut names = BTreeMap::<NaiveDate, String>::new();
    for &(month, start, end, name, _) in &spans {
        for day in start..=end {
            let label = names.entry(date(month, day)).or_default();
            if !label.is_empty() {
                label.push_str(" · ");
            }
            label.push_str(name);
        }
    }
    for (month, start, end, name, rule) in spans {
        if matches!(rule, Never) {
            continue;
        }
        let substitute = (start..=end).any(|day| {
            let dt = date(month, day);
            dt.weekday() == Weekday::Sun
                || (matches!(rule, Weekend) && dt.weekday() == Weekday::Sat)
                || ((matches!(rule, Sunday) || name == "어린이날") && names[&dt] != name)
        });
        if substitute {
            let mut next = date(month, end) + Days::new(1);
            while matches!(next.weekday(), Weekday::Sat | Weekday::Sun) || names.contains_key(&next)
            {
                next = next + Days::new(1);
            }
            names.insert(next, "대체공휴일".into());
        }
    }
    names
}
