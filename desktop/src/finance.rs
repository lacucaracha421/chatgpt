//! The month view and edits use the same ledger rows as Home. A form keeps
//! the exact revision it opened against until the host acknowledges the save.
use crate::{
    home_ledger::{
        charges_from, confirmations, date, detail, entries, items, money, month_notes, pending,
        price,
    },
    Board, Finance, FinanceRow, Trial,
};
use chrono::{Datelike, Months, NaiveDate};
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{cmp::Reverse, rc::Rc};

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn first(day: NaiveDate) -> NaiveDate {
    day.with_day(1).unwrap()
}
fn number(v: &Value) -> String {
    v.as_u64().map(|n| n.to_string()).unwrap_or_default()
}
fn model(rows: Vec<FinanceRow>) -> ModelRc<FinanceRow> {
    Rc::new(VecModel::from(rows)).into()
}
fn short(day: NaiveDate, today: NaiveDate) -> String {
    day.format(if day.year() == today.year() {
        "%-m.%-d"
    } else {
        "%Y.%-m.%-d"
    })
    .to_string()
}

fn parse_day(raw: &str, month: NaiveDate) -> Option<NaiveDate> {
    let parts: Vec<_> = raw.trim().split(['-', '.', '/', ' ']).collect();
    let (year, m, d) = match parts.as_slice() {
        [d] => (month.year(), month.month(), *d),
        [m, d] => (month.year(), m.parse().ok()?, *d),
        [y, m, d] if y.len() == 4 => (y.parse().ok()?, m.parse().ok()?, *d),
        _ => return None,
    };
    NaiveDate::from_ymd_opt(year, m, d.parse().ok()?).filter(|d| (1..=9999).contains(&d.year()))
}

fn amount(raw: &str) -> Option<u64> {
    let mut parts = raw.split(',');
    let first = parts.next()?;
    if first.is_empty() || (raw.contains(',') && first.len() > 3) || parts.any(|s| s.len() != 3) {
        return None;
    }
    let digits = raw.replace(',', "");
    if !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|n| *n < 1_000_000_000_000)
}

struct Ledger {
    rows: Vec<Value>,
    today: NaiveDate,
}

impl Ledger {
    fn render(&self, app: &Trial, month: NaiveDate) {
        let ui = app.global::<Finance>();
        let hidden = app.global::<Board>().get_hidden();
        let won = |n| money(n, hidden);
        let today = self.today;
        let ledger = &self.rows[0];
        ui.set_month(month.to_string().into());
        ui.set_month_label(month.format("%Y년 %-m월").to_string().into());
        ui.set_current(month == first(today));
        let d = detail(&self.rows, today, month, hidden);
        ui.set_income(d.income.into());
        ui.set_expense(d.expense.into());

        let months = month_notes(&self.rows, text(&ledger["id"]));
        let mut records = entries(&months);
        let mut total = 0;
        let mut equivalent = 0;
        let mut events = Vec::new();
        let mut active = Vec::new();
        let mut ended = Vec::new();
        let mut lines = Vec::new();
        let paid = confirmations(&records);
        let originals: std::collections::HashSet<_> = items(&ledger["recurring"])
            .filter_map(|r| r["forkOf"].as_str())
            .collect();
        for sub in items(&ledger["recurring"]) {
            let id = text(&sub["id"]);
            let name = text(&sub["name"]);
            let until = date(&sub["until"]);
            let expired = until.is_some_and(|u| u <= today);
            let start = date(&sub["start"]);
            let trial = sub["trial"] == true;
            let current = trial && !expired && start.is_some_and(|d| d > today);
            let next = charges_from(sub, today).and_then(|mut i| i.next());
            let price_now = price(sub, today).unwrap_or_default();
            let cost = next.and_then(|d| price(sub, d)).unwrap_or(price_now);
            let every = sub["every"].as_u64().unwrap_or(1).max(1);
            let (cycle, monthly) = match text(&sub["unit"]) {
                "year" => (format!("{every}년 갱신"), cost as f64 / (12 * every) as f64),
                "week" => (
                    format!("{every}주마다"),
                    (cost * 52) as f64 / (12 * every) as f64,
                ),
                _ => (
                    if every == 1 {
                        "매달".into()
                    } else {
                        format!("{every}달마다")
                    },
                    cost as f64 / every as f64,
                ),
            };
            let mut pills = vec![cycle];
            if current {
                pills.push("무료 체험".into());
            }
            if expired {
                pills.push("종료됨".into());
            } else if until.is_some() {
                pills.push("해지 예약".into());
            }
            if sub["forkOf"].is_string() || originals.contains(id) {
                pills.push("변경 충돌".into());
            }
            if !expired && next.is_some() {
                equivalent += monthly.round() as u64;
            }
            let hint = if let Some(day) = next {
                format!("{} · {}", short(day, today), won(cost))
            } else if let Some(end) = until {
                format!("{}까지 사용", short(end, today))
            } else {
                "결제 없음".into()
            };
            let row = FinanceRow {
                id: id.into(),
                title: name.into(),
                detail: pills.join(" · ").into(),
                amount: if current {
                    "무료".into()
                } else {
                    won(price_now).into()
                },
                hint: hint.into(),
                ..Default::default()
            };
            if expired {
                ended.push(row);
            } else {
                active.push((
                    next.or(until).unwrap_or(NaiveDate::MAX),
                    text(&sub["order"]),
                    row,
                ));
            }
            let mut event = |day: NaiveDate, label: String, value: String| {
                if month == first(today) && day < today {
                    return;
                }
                let days = (day - today).num_days();
                let notice = if days >= 0
                    && sub["remindDays"]
                        .as_i64()
                        .is_some_and(|limit| days <= limit)
                {
                    if days == 0 {
                        " · 오늘".to_owned()
                    } else {
                        format!(" · D-{days}")
                    }
                } else {
                    String::new()
                };
                events.push((
                    day,
                    FinanceRow {
                        id: id.into(),
                        title: label.into(),
                        detail: format!("{}{notice}", short(day, today)).into(),
                        amount: value.into(),
                        ..Default::default()
                    },
                ));
            };
            for day in pending(sub, month, paid.get(id)) {
                let cost = price(sub, day).unwrap_or(0);
                total += cost;
                event(
                    day,
                    if trial && start == Some(day) {
                        format!("{name} · 무료 끝")
                    } else {
                        name.to_owned()
                    },
                    won(cost),
                );
                lines.push((
                    day,
                    "",
                    FinanceRow {
                        id: id.into(),
                        date: day.to_string().into(),
                        title: name.into(),
                        detail: format!(
                            "{} · 구독 {}",
                            short(day, today),
                            if day <= today { "결제" } else { "예정" }
                        )
                        .into(),
                        amount: won(cost).into(),
                        hint: "결제 확인".into(),
                    },
                ));
            }
            if let Some(end) = until.filter(|d| first(*d) == month) {
                event(end, format!("{name} · 끝남"), "해지 예약".into());
            }
        }
        records.sort_by_key(|e| text(&e["id"]));
        for entry in records {
            let value = entry["amount"].as_u64().unwrap_or_default();
            if date(&entry["recurring"]["date"]).is_some_and(|day| first(day) == month) {
                total += value;
            }
            let Some(day) = date(&entry["date"]).filter(|d| first(*d) == month) else {
                continue;
            };
            let incoming = entry["in"] == true;
            let tag = if entry["recurring"].is_object() {
                if value == 0 {
                    "이번 달 건너뜀"
                } else {
                    "고정·구독 확정"
                }
            } else if incoming {
                "들어온 돈"
            } else if entry["planned"].is_string() {
                "계획"
            } else {
                "지출"
            };
            let name = text(&entry["name"]);
            lines.push((
                day,
                text(&entry["createdAt"]),
                FinanceRow {
                    id: text(&entry["id"]).into(),
                    title: if name.is_empty() {
                        "이름 없음"
                    } else {
                        name
                    }
                    .into(),
                    detail: format!("{} · {tag}", short(day, today)).into(),
                    amount: format!("{}{}", if incoming { "+" } else { "" }, won(value)).into(),
                    ..Default::default()
                },
            ));
        }
        lines.sort_by_key(|(day, created, _)| Reverse((*day, *created)));
        active.sort_by_key(|(day, order, _)| (*day, *order));
        events.sort_by_key(|(day, _)| *day);
        ui.set_total(won(total).into());
        ui.set_monthly(won(equivalent).into());
        ui.set_events(model(events.into_iter().map(|(_, row)| row).collect()));
        ui.set_active(model(active.into_iter().map(|(_, _, row)| row).collect()));
        ui.set_ended(model(ended));
        ui.set_entries(model(lines.into_iter().map(|(_, _, row)| row).collect()));
    }

    fn open(&self, app: &Trial, mode: i32, id: &str, charge: &str) {
        let ledger = &self.rows[0];
        let ui = app.global::<Finance>();
        let board = app.global::<Board>();
        if !board.get_writable() || board.get_busy() || ui.get_editing() {
            return;
        }
        let month = ui.get_month().parse().unwrap_or(first(self.today));
        let default_day = if month == first(self.today) {
            self.today
        } else {
            month
        };
        let months = month_notes(&self.rows, text(&ledger["id"]));
        let mut month_id = "";
        let mut month_revision = 0;
        let linked = !charge.is_empty();
        let item = if id.is_empty() {
            &Value::Null
        } else if mode == 2 || linked {
            let Some(item) = items(&ledger["recurring"]).find(|s| s["id"] == id) else {
                return;
            };
            item
        } else {
            let Some(item) = entries(&months).into_iter().find(|e| e["id"] == id) else {
                return;
            };
            let Some(owner) = months
                .into_iter()
                .find(|m| items(&m["entries"]).any(|e| std::ptr::eq(e, item)))
            else {
                return;
            };
            month_id = text(&owner["id"]);
            month_revision = owner["localRevision"].as_i64().unwrap_or_default();
            item
        };
        let mut base = json!({"id":ledger["id"],"revision":ledger["localRevision"],"monthId":month_id,"monthRevision":month_revision});
        if linked {
            base["charge"] = json!({"id":id,"date":charge});
        }
        let day = charge
            .parse()
            .ok()
            .or_else(|| date(&item["date"]))
            .or_else(|| date(&item["start"]))
            .unwrap_or(default_day);
        let price = if mode == 3 {
            ledger["income"].as_u64()
        } else if linked {
            price(item, day)
        } else {
            item["amount"].as_u64()
        };
        let from = date(&item["trialFrom"]);
        let trial_months = from
            .map(|d| ((day.year() - d.year()) * 12 + day.month() as i32 - d.month() as i32).max(1))
            .unwrap_or(1);
        ui.set_forked(
            mode == 2
                && !id.is_empty()
                && (item["forkOf"].is_string()
                    || items(&ledger["recurring"]).any(|r| r["forkOf"] == id)),
        );
        ui.set_confirm_keep(false);
        ui.set_original(text(&item["name"]).into());
        ui.set_name(text(&item["name"]).into());
        ui.set_amount(
            price
                .map(|n| money(n, false).trim_start_matches('₩').to_string())
                .unwrap_or_default()
                .into(),
        );
        ui.set_date(day.to_string().into());
        ui.set_income_day(number(&ledger["incomeDay"]).into());
        ui.set_incoming(item["in"] == true);
        ui.set_linked(linked || item["recurring"].is_object() || item["planned"].is_string());
        ui.set_unit(
            if id.is_empty() {
                "month"
            } else {
                text(&item["unit"])
            }
            .into(),
        );
        ui.set_every(item["every"].as_u64().unwrap_or(1).to_string().into());
        ui.set_trial(item["trial"] == true);
        ui.set_trial_from(from.unwrap_or(self.today).to_string().into());
        ui.set_free_months(trial_months.to_string().into());
        ui.set_effective(self.today.to_string().into());
        ui.set_remind(number(&item["remindDays"]).into());
        ui.set_until(text(&item["until"]).into());
        ui.set_memo(text(&item["memo"]).into());
        ui.set_history(
            items(&item["priceHistory"])
                .map(|h| {
                    format!(
                        "{} 이전  {}",
                        text(&h["until"]),
                        money(h["amount"].as_u64().unwrap_or(0), board.get_hidden())
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
                .into(),
        );
        ui.set_change_price(false);
        ui.set_existing(!id.is_empty() && !linked);
        ui.set_confirm_remove(false);
        ui.set_problem("".into());
        ui.set_mode(mode);
        let weak = app.as_weak();
        let id = if linked { String::new() } else { id.to_owned() };
        let original_from = from;
        ui.on_commit(move |remove| {
            let Some(app) = weak.upgrade() else { return };
            let board = app.global::<Board>();
            if board.get_busy() || !board.get_writable() {
                return;
            }
            let ui = app.global::<Finance>();
            if ui.get_confirm_keep() {
                ui.set_confirm_keep(false);
                if remove && ui.get_forked() && !board.get_dirty() {
                    let mut cmd = base.clone();
                    cmd["op"] = json!("subscription");
                    cmd["keepOnly"] = json!(true);
                    cmd["recurring"] = json!({"id":id});
                    crate::board::submit(&app, cmd);
                }
                return;
            }
            match command(&app, base.clone(), month, &id, remove, original_from) {
                Ok(cmd) => crate::board::submit(&app, cmd),
                Err(msg) => ui.set_problem(msg.into()),
            }
        });
    }
}

fn command(
    app: &Trial,
    mut cmd: Value,
    month: NaiveDate,
    id: &str,
    remove: bool,
    original_from: Option<NaiveDate>,
) -> Result<Value, &'static str> {
    let ui = app.global::<Finance>();
    let kind = ui.get_mode();
    let (op, target) = match kind {
        1 => ("entry", "entry"),
        2 => ("subscription", "recurring"),
        3 => ("income", "income"),
        _ => return Err("편집할 항목 선택"),
    };
    cmd["op"] = json!(op);
    if remove {
        if id.is_empty() {
            return Err("저장된 항목 선택");
        }
        cmd["remove"] = json!(true);
        cmd[target] = json!({"id":id});
        return Ok(cmd);
    }
    let optional =
        |raw: slint::SharedString, min: u64, max: u64| -> Result<Option<u64>, &'static str> {
            if raw.trim().is_empty() {
                return Ok(None);
            }
            raw.trim()
                .parse()
                .ok()
                .filter(|n| (min..=max).contains(n))
                .map(Some)
                .ok_or("입력한 숫자 확인 필요")
        };
    let raw = ui.get_amount();
    let plus = kind == 1 && raw.trim().starts_with('+');
    let sum = amount(if plus { &raw.trim()[1..] } else { raw.trim() });
    if kind == 3 {
        if !raw.trim().is_empty() && sum.is_none() {
            return Err("수입 금액 확인 필요");
        }
        cmd["income"] = json!(sum);
        cmd["incomeDay"] = json!(optional(ui.get_income_day(), 1, 31)?);
        return Ok(cmd);
    }
    let sum = sum.ok_or("금액은 0 이상의 정수만 입력 가능")?;
    let name = ui.get_name();
    if name.trim().chars().count() > 100 || (kind == 2 && name.trim().is_empty()) {
        return Err("이름은 1~100자까지 입력 가능");
    }
    let date = parse_day(&ui.get_date(), month).ok_or("날짜 확인 필요")?;
    let mut row = json!({"id":id,"name":name.trim(),"amount":sum});
    if kind == 1 {
        let incoming = ui.get_incoming() || plus;
        if incoming && ui.get_linked() {
            return Err("구독이나 계획에 연결된 내역은 지출로만 저장 가능");
        }
        row["date"] = json!(date.to_string());
        row["in"] = json!(incoming);
        if cmd["charge"].is_object() {
            row["recurring"] = cmd["charge"].take();
        }
    } else {
        let until = ui.get_until();
        if !until.is_empty() && parse_day(&until, month).is_none() {
            return Err("해지 날짜 확인 필요");
        }
        row["until"] = json!(parse_day(&until, month).map(|d| d.to_string()));
        row["unit"] = json!(ui.get_unit().as_str());
        row["every"] =
            json!(optional(ui.get_every(), 1, 120)?.ok_or("주기 간격 입력 필요")?);
        row["trial"] = json!(ui.get_trial());
        if ui.get_trial() && (original_from.is_some() || ui.get_trial_changed()) {
            let from = parse_day(&ui.get_trial_from(), month)
                .filter(|d| *d < date)
                .ok_or("무료 시작일은 첫 결제일보다 앞서야 합니다.")?;
            optional(ui.get_free_months(), 1, 120)?.ok_or("무료 개월 수 확인 필요")?;
            row["trialFrom"] = json!(from.to_string());
        } else {
            row["trialFrom"] = Value::Null;
        }
        row["start"] = json!(date.to_string());
        row["remindDays"] = json!(optional(ui.get_remind(), 0, 30)?);
        row["memo"] = json!(ui.get_memo().as_str());
        if ui.get_change_price() {
            row["effective"] = json!(parse_day(&ui.get_effective(), month)
                .ok_or("가격 적용일 확인 필요")?
                .to_string());
        }
    }
    cmd[target] = row;
    Ok(cmd)
}

fn close_editor(app: &Trial) {
    let ui = app.global::<Finance>();
    ui.set_mode(0);
    ui.set_forked(false);
    ui.set_confirm_keep(false);
    ui.set_confirm_remove(false);
    ui.set_trial_changed(false);
    ui.set_original("".into());
    ui.set_name("".into());
    ui.set_memo("".into());
    ui.set_amount("".into());
    ui.set_history("".into());
    ui.set_date("".into());
    ui.set_income_day("".into());
    ui.set_trial_from("".into());
    ui.set_until("".into());
    ui.set_effective("".into());
    ui.set_remind("".into());
    ui.set_problem("".into());
    ui.on_commit(|_| {});
}
pub fn saved(app: &Trial) {
    let ui = app.global::<Finance>();
    if ui.get_mode() == 1 {
        if let Ok(month) = ui.get_month().parse() {
            if let Some(day) = parse_day(&ui.get_date(), month) {
                ui.set_month(first(day).to_string().into());
            }
        }
    }
    app.global::<Board>().set_dirty(false);
    close_editor(app);
}
pub fn clear(app: &Trial) {
    let ui = app.global::<Finance>();
    close_editor(app);
    ui.on_shift(|_| {});
    ui.on_show(|_, _, _| {});
    ui.set_records(false);
    ui.set_month("".into());
    ui.set_month_label("".into());
    ui.set_ledger("".into());
    ui.set_income("".into());
    ui.set_expense("".into());
    ui.set_total("".into());
    ui.set_monthly("".into());
    ui.set_active(Default::default());
    ui.set_entries(Default::default());
    ui.set_ended(Default::default());
    ui.set_events(Default::default());
}

pub fn present(app: &Trial, rows: &[Value], ledger_id: &str, today: NaiveDate) {
    let Some(ledger) = rows
        .iter()
        .find(|r| r["id"] == ledger_id && r["type"] == "ledger" && r["deleted"] != true)
    else {
        clear(app);
        return;
    };
    let mut selected = vec![ledger.clone()];
    selected.extend(month_notes(rows, ledger_id).into_iter().cloned());
    let data = Rc::new(Ledger {
        rows: selected,
        today,
    });
    let ui = app.global::<Finance>();
    if ui.get_ledger() != ledger_id {
        clear(app);
        ui.set_ledger(ledger_id.into());
    }
    ui.set_today(today.to_string().into());
    let month = ui.get_month().parse().unwrap_or(first(today));
    data.render(app, month);
    let weak = app.as_weak();
    let view = data.clone();
    ui.on_shift(move |delta| {
        if let Some(app) = weak.upgrade() {
            let ui = app.global::<Finance>();
            if ui.get_editing() {
                return;
            }
            let current = ui.get_month().parse::<NaiveDate>().unwrap_or(first(today));
            let date = match delta {
                0 => Some(first(today)),
                1 => current.checked_add_months(Months::new(1)),
                _ => current.checked_sub_months(Months::new(1)),
            };
            if let Some(day) = date.filter(|d| (1..=9999).contains(&d.year())) {
                view.render(&app, day);
            }
        }
    });
    let weak = app.as_weak();
    ui.on_show(move |kind, id, charge| {
        if let Some(app) = weak.upgrade() {
            data.open(&app, kind, &id, &charge);
        }
    });
}

pub fn attach(app: &Trial) {
    let ui = app.global::<Finance>();
    let weak = app.as_weak();
    ui.on_back(move || {
        let Some(app) = weak.upgrade() else {
            return false;
        };
        let ui = app.global::<Finance>();
        if !ui.get_editing() {
            return false;
        }
        if app.global::<Board>().get_busy() {
            return true;
        }
        if ui.get_confirm_keep() {
            ui.set_confirm_keep(false);
        } else if ui.get_confirm_remove() {
            ui.set_confirm_remove(false);
        } else if !app.global::<Board>().get_dirty() {
            close_editor(&app);
        }
        true
    });
    let weak = app.as_weak();
    ui.on_save(move || {
        if let Some(app) = weak.upgrade() {
            app.global::<Finance>().invoke_commit(false);
        }
    });
    let weak = app.as_weak();
    ui.on_recalculate(move |cancel| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let ui = app.global::<Finance>();
        let Ok(today) = ui.get_today().parse() else {
            return;
        };
        if cancel {
            let Some(start) = parse_day(&ui.get_date(), today) else {
                return;
            };
            let every = ui.get_every().parse::<u32>().unwrap_or_default();
            let row =
                json!({"unit":ui.get_unit().as_str(),"every":every,"start":start.to_string()});
            if let Some(day) = charges_from(&row, today).and_then(|mut it| it.next()) {
                ui.set_until(day.to_string().into());
            }
        } else {
            ui.set_trial_changed(true);
            let Some(from) = parse_day(&ui.get_trial_from(), today) else {
                return;
            };
            let months = ui.get_free_months().parse::<u32>().unwrap_or_default();
            if (1..=120).contains(&months) {
                if let Some(start) = from.checked_add_months(Months::new(months)) {
                    ui.set_date(start.to_string().into());
                }
            }
        }
    });
}
