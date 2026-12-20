//! Home calendar payments span all ledgers. The day panel follows homeLedger
//! and monthSummary so it never combines unrelated accounts.
use super::home_notes::Payment;
use chrono::{Datelike, Days, Months, NaiveDate};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn date(value: &Value) -> Option<NaiveDate> {
    let text = value.as_str()?;
    if text.len() != 10 {
        return None;
    }
    text.parse().ok()
}

pub(crate) fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn visible(row: &Value) -> bool {
    row["deleted"] != true && row["concealed"] != true && row["redacted"] != true
}

fn ledgers(rows: &[Value]) -> impl Iterator<Item = &Value> {
    rows.iter()
        .filter(|n| visible(n) && n["type"] == "ledger" && n["archived"] != true)
}

// Month notes are archived by design. A moved entry may appear in two months:
// prefer its matching month, then the newest copy.
pub(crate) fn month_notes<'a>(rows: &'a [Value], ledger: &str) -> Vec<&'a Value> {
    let mut months: Vec<_> = rows
        .iter()
        .filter(|n| visible(n) && n["type"] == "ledger-month" && n["ledger"] == ledger)
        .collect();
    months.sort_by_key(|&n| Reverse(n["updatedAt"].as_str()));
    months
}

pub(crate) fn entries<'a>(months: &[&'a Value]) -> Vec<&'a Value> {
    let mut chosen = BTreeMap::<&str, (bool, &Value)>::new();
    for &month in months {
        for entry in items(&month["entries"]) {
            let Some(id) = entry["id"].as_str() else {
                continue;
            };
            let matching =
                entry["date"].as_str().and_then(|s| s.get(..7)) == month["month"].as_str();
            if !chosen.contains_key(id) || (matching && !chosen[id].0) {
                chosen.insert(id, (matching, entry));
            }
        }
    }
    chosen.into_values().map(|(_, entry)| entry).collect()
}

pub(crate) fn confirmations<'a>(entries: &[&'a Value]) -> BTreeMap<&'a str, Vec<NaiveDate>> {
    let mut result = BTreeMap::<_, Vec<_>>::new();
    for &entry in entries {
        let reference = &entry["recurring"];
        if let (Some(id), Some(day)) = (reference["id"].as_str(), date(&reference["date"])) {
            result.entry(id).or_default().push(day);
        }
    }
    result
}

pub(crate) fn charges_from(
    item: &Value,
    from: NaiveDate,
) -> Option<impl Iterator<Item = NaiveDate>> {
    let start = date(&item["start"])?;
    let until = if item["until"].is_null() {
        None
    } else {
        Some(date(&item["until"])?)
    };
    let every = item["every"].as_u64().filter(|n| (1..=120).contains(n))?;
    let months = (from.year() - start.year()) * 12 + from.month() as i32 - start.month() as i32;
    let (distance, step, weekly) = match item["unit"].as_str()? {
        "week" => ((from - start).num_days().max(0) as u64, every * 7, true),
        "month" => (months.max(0) as u64, every, false),
        "year" => (months.max(0) as u64, every * 12, false),
        _ => return None,
    };
    // Anchor each charge to the original day so February cannot shift March.
    Some(
        (distance / step..)
            .map_while(move |k| {
                if weekly {
                    start.checked_add_days(Days::new(k * step))
                } else {
                    start.checked_add_months(Months::new((k * step).try_into().ok()?))
                }
            })
            .skip_while(move |day| *day < from)
            .take_while(move |day| until.is_none_or(|stop| *day < stop)),
    )
}

pub(crate) fn pending(
    item: &Value,
    month: NaiveDate,
    paid: Option<&Vec<NaiveDate>>,
) -> impl Iterator<Item = NaiveDate> {
    let mut due: Vec<_> = charges_from(item, month)
        .into_iter()
        .flatten()
        .take_while(|d| d.with_day(1) == Some(month))
        .collect();
    // Match the whole month before clipping to the visible grid. A confirmation
    // for a changed schedule covers the first free slot, including a zero skip.
    let mut unmatched = 0;
    for day in paid.into_iter().flatten() {
        if day.with_day(1) == Some(month) {
            if let Some(i) = due.iter().position(|d| d == day) {
                due.remove(i);
            } else {
                unmatched += 1;
            }
        }
    }
    due.into_iter().skip(unmatched)
}

pub(crate) fn price(item: &Value, day: NaiveDate) -> Option<u64> {
    let period = items(&item["priceHistory"])
        .find(|p| date(&p["until"]).is_some_and(|until| day < until))
        .unwrap_or(item);
    period["amount"].as_u64()
}

pub(crate) fn money(amount: u64, hidden: bool) -> String {
    if hidden {
        return "••••".into();
    }
    let mut text = amount.to_string();
    let mut at = text.len();
    while at > 3 {
        at -= 3;
        text.insert(at, ',');
    }
    format!("₩{text}")
}

pub fn payments(
    rows: &[Value],
    today: NaiveDate,
    shown: NaiveDate,
) -> BTreeMap<String, Vec<Payment>> {
    let first = shown.with_day(1).unwrap();
    let start = first - Days::new(first.weekday().num_days_from_sunday().into());
    let end = start + Days::new(41);
    let current = today.with_day(1).unwrap();
    let months = BTreeSet::from([
        start.with_day(1).unwrap(),
        first,
        end.with_day(1).unwrap(),
        current,
    ]);
    let mut events = Vec::new();
    for ledger in ledgers(rows) {
        let Some(id) = ledger["id"].as_str() else {
            continue;
        };
        let paid = confirmations(&entries(&month_notes(rows, id)));
        for item in items(&ledger["recurring"]) {
            let (Some(key), Some(name), Some(anchor)) = (
                item["id"].as_str(),
                item["name"].as_str(),
                date(&item["start"]),
            ) else {
                continue;
            };
            for &month in &months {
                for day in pending(item, month, paid.get(key)) {
                    if month != current && !(start..=end).contains(&day) {
                        continue;
                    }
                    let detail = if item["trial"] == true && day == anchor {
                        "무료 끝남".into()
                    } else if let Some(price) = price(item, day) {
                        money(price, false)
                    } else {
                        continue;
                    };
                    let payment = Payment {
                        label: name.into(),
                        detail,
                    };
                    events.push((day, id, key, payment));
                }
            }
        }
    }
    events.sort_by_key(|&(day, id, key, _)| (day, id, key));
    let mut result = BTreeMap::<_, Vec<_>>::new();
    for (day, _, _, payment) in events {
        result.entry(day.to_string()).or_default().push(payment);
    }
    result
}

#[derive(Default)]
pub struct Detail {
    pub income: String,
    pub expense: String,
    pub entries: Vec<Payment>,
    pub subscriptions: Vec<Payment>,
}

// Home displays the name and tag on separate lines.
fn row(item: &Value, fallback: &str, tag: &str, detail: String) -> Payment {
    let name = item["name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback);
    Payment {
        label: format!("{}\n{tag}", name.replace(['\n', '\r'], " ")),
        detail,
    }
}

fn entry_row(entry: &Value, hidden: bool) -> Payment {
    let amount = entry["amount"].as_u64().unwrap_or_default();
    let incoming = entry["in"] == true;
    let fallback = if incoming {
        "들어온 돈"
    } else {
        "이름 없음"
    };
    let tag = if entry["recurring"].is_object() {
        if amount == 0 {
            "이번 달 건너뜀"
        } else {
            "고정·구독 확정"
        }
    } else if entry["planned"].is_string() {
        "계획"
    } else if incoming {
        "들어온 돈"
    } else {
        ""
    };
    let mut amount = money(amount, hidden);
    if incoming {
        amount.insert(0, '+');
    }
    row(entry, fallback, tag, amount)
}

fn subscriptions(ledger: &Value, today: NaiveDate, hidden: bool) -> Vec<Payment> {
    let mut active = Vec::new();
    for item in items(&ledger["recurring"]) {
        let until = date(&item["until"]);
        if until.is_some_and(|end| end <= today) {
            continue;
        }
        // The subscription list describes the contract even if a payment has
        // already been confirmed or skipped in this month's records.
        let next = charges_from(item, today).and_then(|mut dates| dates.next());
        let tag = match next.or(until) {
            Some(day) => {
                let pattern = if day.year() == today.year() {
                    "%-m.%-d"
                } else {
                    "%Y.%-m.%-d"
                };
                let suffix = if next.is_none() { "까지" } else { "" };
                format!("{}{suffix}", day.format(pattern))
            }
            None => "결제 없음".into(),
        };
        let amount = next
            .and_then(|day| price(item, day))
            .or_else(|| item["amount"].as_u64());
        if let Some(amount) = amount {
            let order = (
                next.unwrap_or(NaiveDate::MAX),
                item["order"].as_str(),
                item["id"].as_str(),
            );
            active.push((order, row(item, "이름 없음", &tag, money(amount, hidden))));
        }
    }
    active.sort_by_key(|(order, _)| *order);
    active.into_iter().map(|(_, payment)| payment).collect()
}

pub fn detail(rows: &[Value], today: NaiveDate, selected: NaiveDate, hidden: bool) -> Detail {
    // Home uses the oldest ledger with subscriptions, falling back to the oldest ledger.
    let Some(ledger) = ledgers(rows).min_by_key(|&n| {
        (
            items(&n["recurring"]).next().is_none(),
            n["createdAt"].as_str(),
            n["id"].as_str(),
        )
    }) else {
        return Detail::default();
    };
    let Some(id) = ledger["id"].as_str() else {
        return Detail::default();
    };
    let month = selected.with_day(1).unwrap();
    let key = selected.format("%Y-%m").to_string();
    let notes = month_notes(rows, id);
    let records = entries(&notes);
    let mut income = notes
        .iter()
        .filter(|n| n["month"] == key)
        .find_map(|n| n["income"].as_u64())
        .or_else(|| ledger["income"].as_u64())
        .unwrap_or_default();
    let mut expense = 0;
    let mut day = Vec::new();
    for &entry in &records {
        let Some(when) = date(&entry["date"]) else {
            continue;
        };
        if when.with_day(1) != Some(month) {
            continue;
        }
        let amount = entry["amount"].as_u64().unwrap_or_default();
        if entry["in"] == true {
            income += amount;
        } else {
            expense += amount;
        }
        if when == selected {
            day.push(entry);
        }
    }
    // A scheduled charge becomes spent on its due date. The confirmation can
    // be in a different month, so use every record when resolving charges.
    if month <= today {
        let paid = confirmations(&records);
        for item in items(&ledger["recurring"]) {
            let Some(id) = item["id"].as_str() else {
                continue;
            };
            expense += pending(item, month, paid.get(id))
                .take_while(|d| *d <= today)
                .filter_map(|d| price(item, d))
                .sum::<u64>();
        }
    }
    day.sort_by_key(|&e| (Reverse(e["createdAt"].as_str()), e["id"].as_str()));
    Detail {
        income: money(income, hidden),
        expense: money(expense, hidden),
        entries: day.into_iter().map(|e| entry_row(e, hidden)).collect(),
        subscriptions: subscriptions(ledger, today, hidden),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn day_records_use_one_ledger_and_count_each_charge_once() {
        let rows = [
            json!({"type":"ledger", "id":"plain", "createdAt":"2025-01-01", "income":1}),
            json!({"type":"ledger", "id":"main", "createdAt":"2025-05-10", "income":1000, "recurring":[
                {"id":"sub", "name":"구독", "every":1, "unit":"month", "start":"2026-01-31", "amount":500},
                {"id":"expired", "name":"종료", "every":1, "unit":"month", "start":"2026-02-01", "until":"2026-02-05", "amount":150}
            ]}),
            json!({"type":"ledger-month", "ledger":"main", "month":"2026-02", "income":2000, "entries":[
                {"id":"confirmed", "date":"2026-02-28", "amount":400, "createdAt":"2026-02-28T12:00Z", "recurring":{"id":"sub","date":"2026-02-28"}},
                {"id":"refund", "date":"2026-02-28", "in":true, "amount":300, "createdAt":"2026-02-28T13:00Z"}
            ]}),
            json!({"type":"ledger-month", "ledger":"main", "month":"2026-03", "updatedAt":"2026-03-05", "entries":[
                {"id":"confirmed", "date":"2026-02-28", "amount":900},
                {"id":"next", "date":"2026-03-01", "amount":100}
            ]}),
        ];
        let today = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        let selected = today.pred_opt().unwrap();
        let show = detail(&rows, today, selected, false);
        assert_eq!(show.income, "₩2,300");
        assert_eq!(show.expense, "₩550");
        assert_eq!(show.entries.len(), 2);
        assert_eq!(show.entries[0].detail, "+₩300");
        assert_eq!(show.subscriptions.len(), 1);
        assert_eq!(show.subscriptions[0].label, "구독\n3.31");
        let masked = detail(&rows, today, selected, true);
        assert_eq!(masked.expense, "••••");
        assert_eq!(masked.entries[1].detail, "••••");
        assert_eq!(masked.subscriptions[0].detail, "••••");
    }

    #[test]
    fn month_end_charge_and_archived_confirmation_across_the_grid() {
        let rows = [
            json!({"type":"ledger", "id":"main", "recurring":[
                {"id":"plan", "name":"구독", "every":1, "unit":"month", "start":"2026-01-31",
                 "amount":13500, "priceHistory":[{"until":"2026-10-01","amount":12000}]},
                {"id":"trial", "name":"체험", "every":1, "unit":"week", "start":"2026-10-02",
                 "amount":2500, "trial":true, "until":"2026-10-09"}
            ]}),
            json!({"type":"ledger-month", "ledger":"main", "archived":true, "month":"2026-09",
                "entries":[{"id":"skip", "date":"2026-09-30", "amount":0,
                    "recurring":{"id":"plan","date":"2026-09-30"}}]}),
        ];
        let today = NaiveDate::from_ymd_opt(2026, 12, 16).unwrap();
        let shown = NaiveDate::from_ymd_opt(2026, 9, 1).unwrap();
        let due = payments(&rows, today, shown);
        assert_eq!(due.len(), 3);
        assert_eq!(due["2026-08-31"][0].detail, "₩12,000");
        assert_eq!(due["2026-10-02"].len(), 1);
        assert_eq!(due["2026-10-02"][0].detail, "무료 끝남");
        assert_eq!(due["2026-12-31"][0].detail, "₩13,500");
    }
}
