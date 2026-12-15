//! Only the current candidate and its optional comparison occupy thumbnail memory.
use super::{layout::Images, library, loader, ReviewState, Trial};
use slint::{ComponentHandle, Image, Rgb8Pixel, SharedPixelBuffer};
use std::{cell::Cell, path::PathBuf, rc::Rc, sync::Arc};

struct Page {
    total: i32,
    heading: String,
    detail: String,
    frames: Vec<Option<SharedPixelBuffer<Rgb8Pixel>>>,
}

fn load(root: Option<PathBuf>, label: &str, index: i32) -> Option<Page> {
    let (total, heading, detail, source, count) = if let Some(root) = root {
        let review = library::attention::review(&root, label, index).ok()?;
        let items = review
            .ids
            .iter()
            .map(|id| library::refresh(&root, id).ok().flatten())
            .collect::<Option<Vec<_>>>()?;
        let count = items.len();
        (
            review.total,
            review.heading,
            review.detail,
            Images::Catalog(Arc::new(items)),
            count,
        )
    } else {
        let rows = library::attention::read(None).ok()?;
        let (_, _, value, _) = rows.iter().find(|row| row.0 == label)?;
        let total = value.trim_end_matches('쌍').parse().ok()?;
        let n = index + 1;
        let (heading, detail, count) = match label {
            "확인" => (
                format!("캐릭터 {n}"),
                ["인식 추천", "태그 추천", "다시 확인"][index as usize % 3],
                2,
            ),
            "유사 이미지 검토" => (format!("유사 이미지 {n}"), "기존 이미지 · 비교 대상", 2),
            "미분류 에셋" => (format!("미분류 이미지 {n}"), "분류할 이미지", 1),
            "처리 대기" => (format!("수집 요청 {n}"), "처리 대기 중", 1),
            _ => return None,
        };
        let source = Images::Sample(Arc::new(vec![index as usize, index as usize + 7]));
        (total, heading, detail.to_owned(), source, count)
    };
    let frames = (0..count)
        .map(|id| loader::decode(None, &source, id, false).ok())
        .collect();
    Some(Page {
        total,
        heading,
        detail,
        frames,
    })
}

pub fn attach(app: &Trial, root: Option<PathBuf>) {
    let weak = app.as_weak();
    let version = Rc::new(Cell::new(0_u64));
    app.global::<ReviewState>().on_request(move |label, index| {
        let Some(app) = weak.upgrade() else { return };
        let state = app.global::<ReviewState>();
        let ticket = version.get().wrapping_add(1);
        version.set(ticket);
        state.set_loading(false);
        state.set_failed(false);
        state.set_primary(Default::default());
        state.set_secondary(Default::default());
        state.set_heading(Default::default());
        state.set_detail(Default::default());
        state.set_pair(false);
        if index < 0 || app.get_private_mode() || !app.get_home_open() {
            state.set_total(0);
            return;
        }
        state.set_loading(true);
        let (tx, rx) = futures_channel::oneshot::channel();
        let root = root.clone();
        let weak = weak.clone();
        let version = version.clone();
        let label = label.to_string();
        std::thread::spawn(move || {
            let _ = tx.send(load(root, &label, index));
        });
        slint::spawn_local(async move {
            let page = rx.await.ok().flatten();
            let Some(app) = weak.upgrade() else { return };
            if ticket != version.get()
                || app.get_private_mode()
                || !app.get_home_open()
                || app.get_task_index() < 0
            {
                return;
            }
            let state = app.global::<ReviewState>();
            state.set_loading(false);
            if let Some(page) = page {
                state.set_total(page.total);
                state.set_heading(page.heading.into());
                state.set_detail(page.detail.into());
                state.set_pair(page.frames.len() > 1);
                let mut frames = page.frames.into_iter();
                if let Some(Some(pixels)) = frames.next() {
                    state.set_primary(Image::from_rgb8(pixels));
                }
                if let Some(Some(pixels)) = frames.next() {
                    state.set_secondary(Image::from_rgb8(pixels));
                }
            } else {
                state.set_failed(true);
            }
        })
        .unwrap();
    });
}
