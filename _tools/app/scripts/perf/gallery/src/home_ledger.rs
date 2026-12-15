//! Read-only counterpart of Home's paymentEvents and ledger/monthCharges.
use super::home_notes::Payment;
use chrono::{Datelike, Days, Months, NaiveDate};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn date(value: &Value) -> Option<NaiveDate> {
    let text = value.as_str()?;
    if text.len() != 10 {
        return None;
    }
    text.parse().ok()
}

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn visible(row: &Value) -> bool {
    row["deleted"] != true && row["concealed"] != true && row["redacted"] != true
}

// Month notes are archived by design. A moved entry may appear in two months:
// prefer its matching month, then the newest copy. A zero-amount skip counts too.
fn confirmations<'a>(rows: &'a [Value], ledger: &str) -> BTreeMap<&'a str, Vec<NaiveDate>> {
    let mut months: Vec<_> = rows
        .iter()
        .filter(|n| visible(n) && n["type"] == "ledger-month" && n["ledger"] == ledger)
        .collect();
    months.sort_by_key(|&n| std::cmp::Reverse(n["updatedAt"].as_str()));
    let mut chosen = BTreeMap::<&str, (bool, &Value)>::new();
    for month in months {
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
    let mut result = BTreeMap::<_, Vec<_>>::new();
    for (_, entry) in chosen.into_values() {
        let reference = &entry["recurring"];
        if let (Some(id), Some(day)) = (reference["id"].as_str(), date(&reference["date"])) {
            result.entry(id).or_default().push(day);
        }
    }
    result
}

fn charges(item: &Value, start: NaiveDate, month: NaiveDate) -> Vec<NaiveDate> {
    let Some(every @ 1..=120) = item["every"].as_u64() else {
        return vec![];
    };
    let unit = item["unit"].as_str();
    if unit == Some("week") {
        let period = 7 * every as i64;
        return month
            .iter_days()
            .take_while(|d| d.month() == month.month())
            .filter(|d| *d >= start && (*d - start).num_days() % period == 0)
            .collect();
    }
    let period = match unit {
        Some("month") => every,
        Some("year") => every * 12,
        _ => return vec![],
    };
    let distance = (month.year() - start.year()) * 12 + month.month() as i32 - start.month() as i32;
    if distance < 0 || distance % period as i32 != 0 {
        return vec![];
    }
    // Anchor each charge to the original day so February cannot shift March.
    start
        .checked_add_months(Months::new(distance as u32))
        .into_iter()
        .collect()
}

fn price(item: &Value, day: NaiveDate) -> Option<String> {
    let period = items(&item["priceHistory"])
        .find(|p| date(&p["until"]).is_some_and(|until| day < until))
        .unwrap_or(item);
    let amount = period["amount"].as_u64()?;
    let mut text = amount.to_string();
    let mut at = text.len();
    while at > 3 {
        at -= 3;
        text.insert(at, ',');
    }
    Some(format!("₩{text}"))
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
    for ledger in rows
        .iter()
        .filter(|n| visible(n) && n["type"] == "ledger" && n["archived"] != true)
    {
        let Some(id) = ledger["id"].as_str() else {
            continue;
        };
        let paid = confirmations(rows, id);
        for item in items(&ledger["recurring"]) {
            let (Some(key), Some(name), Some(anchor)) = (
                item["id"].as_str(),
                item["name"].as_str(),
                date(&item["start"]),
            ) else {
                continue;
            };
            let until = date(&item["until"]);
            if until.is_none() && !item["until"].is_null() {
                continue;
            }
            for &month in &months {
                let mut due = charges(item, anchor, month);
                due.retain(|d| until.is_none_or(|stop| *d < stop));
                // Match the whole month before clipping to the visible grid. A
                // confirmation for a changed schedule covers the first free slot.
                let mut unmatched = 0;
                for day in paid.get(key).into_iter().flatten() {
                    if day.with_day(1) == Some(month) {
                        if let Some(i) = due.iter().position(|d| d == day) {
                            due.remove(i);
                        } else {
                            unmatched += 1;
                        }
                    }
                }
                for day in due.into_iter().skip(unmatched) {
                    if month != current && !(start..=end).contains(&day) {
                        continue;
                    }
                    let detail = if item["trial"] == true && day == anchor {
                        "무료 끝남".into()
                    } else if let Some(price) = price(item, day) {
                        price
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
