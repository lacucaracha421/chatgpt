//! Only the selected catalog work needs translated tags and publication details.
use super::*;

#[cfg(feature = "home-account")]
pub(super) const CATEGORIES: [&str; 12] = [
    "",
    "동인지",
    "만화",
    "아티스트 CG",
    "게임 CG",
    "서양",
    "이미지 세트",
    "비성인",
    "코스프레",
    "아시아 포르노",
    "기타",
    "비공개",
];

fn link(label: &str, value: &str) -> ComicLink {
    ComicLink {
        label: label.into(),
        filter: value.into(),
        ..Default::default()
    }
}

fn chip(namespace: &str, value: &str, label: &str) -> ComicLink {
    let group = match namespace {
        "artist" => "작가",
        "group" => "그룹",
        "language" => "언어",
        "parody" => "원작",
        "series" => "시리즈",
        "character" => "등장인물",
        "female" => "여성",
        "male" => "남성",
        "mixed" => "혼합",
        "other" | "misc" => "기타",
        "reclass" => "분류",
        "cosplayer" => "코스플레이어",
        _ => namespace,
    };
    ComicLink {
        section: group.into(),
        namespace: namespace.into(),
        raw: value.into(),
        ..link(&label.replace('_', " "), &comics::tag(namespace, value))
    }
}

pub(super) fn layout(tags: ModelRc<ComicLink>, width: f32) -> ModelRc<ComicLink> {
    let mut rows = Vec::new();
    let mut last = slint::SharedString::new();
    let (mut x, mut y) = (0., 0.);
    for mut item in tags.iter() {
        let span = (20.
            + item
                .label
                .chars()
                .map(|c| if c.is_ascii() { 7.5 } else { 12.5 })
                .sum::<f32>())
        .min(width.max(1.));
        let first = item.section != last;
        if !rows.is_empty() && (first || x + span > width) {
            y += if first { 34. } else { 30. };
            x = 0.;
        }
        last = item.section.clone();
        item.heading = first;
        item.px = x;
        item.py = y;
        item.span = span;
        x += span + 4.;
        rows.push(item);
    }
    ModelRc::new(VecModel::from(rows))
}

pub(super) fn reset(ui: &Comics<'_>) {
    ui.set_tags(Default::default());
    ui.set_facts(Default::default());
    ui.set_dated(Default::default());
    ui.set_summary(Default::default());
}

pub(super) fn show(app: &Trial, s: &mut State, index: usize) {
    let ui = app.global::<Comics>();
    reset(&ui);
    s.reader = Ticket::default();
    reader::prime(app, s, index);
    s.detail.store(true, Ordering::Relaxed);
    s.detail = Ticket::default();
    let Some(card) = s.cards.get(index) else {
        ui.set_pages(0);
        return;
    };
    ui.set_pages(card.pages);
    if !ui.get_catalog() {
        return;
    }
    if matches!(card.media, Media::Sample(_)) {
        ui.set_tags(ModelRc::new(VecModel::from(vec![
            chip("artist", "summer", "윤여름"),
            chip("language", "korean", "한국어"),
            chip("series", "letters", "편지 모음"),
            chip("other", "full_color", "컬러"),
            chip("other", "digital", "디지털"),
        ])));
        ui.set_facts(ModelRc::new(VecModel::from(vec![
            link("원제", &card.title),
            link("조회", "421"),
        ])));
        ui.set_summary("윤여름 · 만화 · 24쪽".into());
        ui.set_dated(format!("{} · 2026.12.01", card.language).into());
    }
    #[cfg(feature = "home-account")]
    if let Media::Catalog(path, id, _) = card.media.clone() {
        let ticket = s.detail.clone();
        let weak = app.as_weak();
        let labels = s.labels.clone();
        std::thread::spawn(move || {
            let Some(work) = comics::detail(&path, id, &labels) else {
                return;
            };
            let _ = weak.upgrade_in_event_loop(move |app| {
                if !ticket.load(Ordering::Relaxed) {
                    publish(&app.global::<Comics>(), work);
                }
            });
        });
    }
}

#[cfg(feature = "home-account")]
fn publish(ui: &Comics<'_>, work: app_lib::library::models::CatalogWorkDetail) {
    let mut tags = Vec::new();
    let mut headline = Vec::new();
    let mut dates = Vec::new();
    for group in work.tag_groups {
        let ns = group.namespace.as_str();
        if ns == "artist" {
            headline.extend(group.values.iter().map(|s| s.replace('_', " ")));
        }
        for value in group.values {
            let label = group
                .labels
                .get(&value)
                .map(String::as_str)
                .unwrap_or_else(|| {
                    if ns == "language" {
                        comics::language(&value)
                    } else {
                        &value
                    }
                });
            if ns == "language" {
                dates.push(label.to_owned());
            }
            tags.push(chip(ns, &value, label));
        }
    }
    if let Some(name) = work
        .category
        .and_then(|n| CATEGORIES.get(n as usize))
        .filter(|s| !s.is_empty())
    {
        headline.push(name.to_string());
    }
    headline.push(format!("{}쪽", work.file_count));
    let mut facts = vec![link("원제", &work.title)];
    if let Some(jp) = work.title_jpn.filter(|s| !s.is_empty() && *s != work.title) {
        facts.push(link("일본어 제목", &jp));
    }
    if let Some(name) = work.uploader.filter(|s| !s.is_empty()) {
        facts.push(link("업로더", &name));
    }
    for (key, stamp) in [("게시일", work.posted), ("수정일", work.updated)] {
        if let Some(d) = stamp.and_then(|t| chrono::DateTime::from_timestamp(t, 0)) {
            let date = d
                .with_timezone(&chrono::Local)
                .format("%Y.%m.%d")
                .to_string();
            facts.push(link(key, &date));
            if key == "게시일" {
                dates.push(date);
            }
        }
    }
    if let Some(size) = work.file_size {
        facts.push(link("크기", &format!("{:.1} MB", size as f64 / 1048576.)));
    }
    if let Some(rating) = work.rating {
        facts.push(link("평점", &format!("{:.2}", rating as f64 / 100.)));
    }
    facts.push(link("조회", &work.views.to_string()));
    ui.set_tags(ModelRc::new(VecModel::from(tags)));
    ui.set_facts(ModelRc::new(VecModel::from(facts)));
    ui.set_summary(headline.join(" · ").into());
    ui.set_dated(dates.join(" · ").into());
}
