//! Pair only on demand. The session token stays in the browser, and the
//! one-time link never enters the persisted view settings or a text widget.
use super::{Arc, Health, Trial};
use crate::AssetActions;
use chrono::{DateTime, Utc};
use qrcodegen::{Mask, QrCode, QrCodeEcc, QrSegment, Version};
use slint::{ComponentHandle, Image, Rgb8Pixel, SharedPixelBuffer};
use std::{cell::RefCell, rc::Rc};
use url::Url;

struct Link {
    address: String,
    expires: i64,
}

impl Link {
    fn parse((address, expires): (String, String)) -> Option<Self> {
        let url = Url::parse(&address).ok()?;
        let secret = url.fragment()?;
        if url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.path().trim_end_matches('/') != "/extension-pair"
            || !(16..=256).contains(&secret.len())
        {
            return None;
        }
        let expires = DateTime::parse_from_rfc3339(&expires)
            .ok()?
            .timestamp_millis();
        Some(Self { address, expires })
    }

    fn remaining(&self) -> i64 {
        (self.expires - Utc::now().timestamp_millis() + 999).max(0) / 1000
    }

    fn image(&self) -> Option<Image> {
        // Match shared/ui/qrCode.ts (7-M, byte mode, mask 0) and allow a
        // larger symbol when a configured public origin is longer.
        let qr = QrCode::encode_segments_advanced(
            &[QrSegment::make_bytes(self.address.as_bytes())],
            QrCodeEcc::Medium,
            Version::new(7),
            Version::MAX,
            Some(Mask::new(0)),
            false,
        )
        .ok()?;
        let size = (qr.size() + 8) as u32;
        let mut pixels = SharedPixelBuffer::<Rgb8Pixel>::new(size, size);
        for (i, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
            let x = (i as u32 % size) as i32 - 4;
            let y = (i as u32 / size) as i32 - 4;
            let v = if qr.get_module(x, y) { 0 } else { 255 };
            *pixel = Rgb8Pixel::new(v, v, v);
        }
        Some(Image::from_rgb8(pixels))
    }
}

#[derive(Default)]
struct State {
    request: u64,
    link: Option<Link>,
}

pub(crate) fn attach(
    app: &Trial,
    issue: impl Fn() -> Result<(String, String), Health> + Send + Sync + 'static,
) {
    let state = Rc::new(RefCell::new(State::default()));
    let current = state.clone();
    let weak = app.as_weak();
    app.on_copy_pairing(move || {
        let app = weak.unwrap();
        let state = current.borrow();
        if let Some(link) = state.link.as_ref().filter(|link| link.remaining() > 0) {
            let copied = app
                .global::<AssetActions>()
                .invoke_copy(link.address.as_str().into());
            app.set_pairing_note(
                if copied {
                    "링크를 복사했어요."
                } else {
                    "링크를 복사할 수 없어요."
                }
                .into(),
            );
        }
    });
    let issue = Arc::new(issue);
    let weak = app.as_weak();
    app.on_pair_extension(move |mode| {
        let app = weak.unwrap();
        let request = state.borrow().request + 1;
        state.replace(State {
            request,
            link: None,
        });
        app.set_pairing_image(Image::default());
        app.set_pairing_clock(Default::default());
        app.set_pairing_note(Default::default());
        app.set_pairing_busy(mode != 0);
        if mode == 0 {
            return;
        }
        let (tx, rx) = futures_channel::oneshot::channel();
        let issue = issue.clone();
        std::thread::spawn(move || {
            let _ = tx.send(issue());
        });
        let weak = app.as_weak();
        let state = state.clone();
        slint::spawn_local(async move {
            let result = rx.await.unwrap_or(Err(Health::Retry));
            let Some(app) = weak.upgrade() else { return };
            // Closing the panel, F8 and reissue all invalidate older replies.
            if state.borrow().request != request {
                return;
            }
            app.set_pairing_busy(false);
            let link = match result {
                Err(Health::Held) => {
                    app.set_pairing_note("서버 전송이 일시 중지됐어요.".into());
                    return;
                }
                Err(_) => {
                    app.set_pairing_note("발급하지 못했어요. 서버 연결을 확인해 주세요.".into());
                    return;
                }
                Ok(data) => Link::parse(data),
            };
            let Some(link) = link else {
                app.set_pairing_note("서버에서 받은 연결 링크를 확인할 수 없어요.".into());
                return;
            };
            if mode == 1 {
                let Some(image) = link.image() else {
                    app.set_pairing_note("QR 코드를 만들 수 없어요.".into());
                    return;
                };
                app.set_pairing_image(image);
            }
            state.borrow_mut().link = Some(link);
            drop(app);
            loop {
                let Some(app) = weak.upgrade() else { return };
                if state.borrow().request != request {
                    return;
                }
                let seconds = state.borrow().link.as_ref().map_or(0, Link::remaining);
                if seconds == 0 {
                    state.borrow_mut().link = None;
                    app.set_pairing_image(Image::default());
                    app.set_pairing_clock(Default::default());
                    app.set_pairing_note("시간이 만료됐어요. 새로 발급해 주세요.".into());
                    return;
                }
                app.set_pairing_clock(format!("{:02}:{:02}", seconds / 60, seconds % 60).into());
                drop(app);
                crate::bench::delay(500).await;
            }
        })
        .unwrap();
    });
}
