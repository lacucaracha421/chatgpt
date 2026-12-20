//! The origin probe is local only. A page is fetched after the album button
//! approves that exact origin; closing the album forgets the whole session.
use super::Trial;
#[cfg(feature = "home-account")]
pub(crate) mod packs;
#[cfg(not(feature = "home-account"))]
use slint::ComponentHandle;
use std::path::PathBuf;

fn clear(app: &Trial) {
    app.set_album_origin(Default::default());
    app.set_album_rows(Default::default());
    app.set_album_page(0);
    app.set_album_more(false);
    app.set_album_loading(false);
    app.set_album_error(Default::default());
    app.set_album_connected(false);
}

#[cfg(not(feature = "home-account"))]
pub fn attach(app: &Trial, _root: Option<PathBuf>) {
    let weak = app.as_weak();
    app.on_album_request(move |_| {
        if let Some(app) = weak.upgrade() {
            clear(&app);
        }
    });
}

#[cfg(feature = "home-account")]
pub use account::attach;

#[cfg(feature = "home-account")]
mod account {
    use super::{clear, PathBuf, Trial};
    use crate::{library, works, AlbumCard};
    use app_lib::library::home;
    use serde_json::Value;
    use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
    use std::{
        cell::RefCell,
        path::Path,
        rc::Rc,
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
    };

    pub(super) struct Card {
        name: String,
        series: String,
        tier: String,
        level: i32,
        count: i32,
        serial: String,
        art: Option<SharedPixelBuffer<Rgba8Pixel>>,
    }

    impl Card {
        pub(super) fn read(root: Option<&Path>, value: &Value) -> Option<Self> {
            let tier = value["tier"].as_str()?;
            if !matches!(tier, "n" | "r" | "sr" | "ssr" | "ur" | "lr") {
                return None;
            }
            let art = if let Some(root) = root {
                value["artAssetId"]
                    .as_str()
                    .and_then(|id| library::refresh(root, id).ok().flatten())
                    .and_then(|item| item.bytes(false).ok())
                    .and_then(|bytes| works::decode_image(&bytes, 768, false))
            } else {
                works::decode(None, value["artAssetId"].as_str()?, 384)
            };
            Some(Self {
                name: value["characterName"].as_str()?.to_owned(),
                series: value["seriesName"].as_str()?.to_owned(),
                tier: tier.to_ascii_uppercase(),
                level: value["level"].as_u64()?.try_into().ok()?,
                count: value["count"].as_u64()?.try_into().ok()?,
                serial: value["serial"].as_str().unwrap_or_default().to_owned(),
                art,
            })
        }

        pub(super) fn into_row(self) -> AlbumCard {
            AlbumCard {
                name: self.name.into(),
                series: self.series.into(),
                tier: self.tier.into(),
                level: self.level,
                count: self.count,
                serial: self.serial.into(),
                art: self.art.map(Image::from_rgba8).unwrap_or_default(),
            }
        }
    }

    enum Reply {
        Origin(String),
        Page(Vec<Card>, Option<String>),
    }

    fn read(
        root: &Path,
        approved: Option<&str>,
        cursor: Option<&str>,
        current: impl Fn() -> bool,
    ) -> Option<Reply> {
        let response = {
            let (db, _guards) = library::account_connection(root)?;
            let Some(origin) = approved else {
                return home::album_origin(&db).map(Reply::Origin);
            };
            if !current() {
                return None;
            }
            home::album(&db, origin, cursor)?
        };
        let items = response["cards"].as_array()?;
        if items.len() > 12 {
            return None;
        }
        let mut cards = Vec::with_capacity(items.len());
        for item in items {
            if !current() {
                return None;
            }
            cards.push(Card::read(Some(root), item)?);
        }
        let next = response["nextCursor"]
            .as_str()
            .filter(|s| !s.is_empty() && Some(*s) != cursor)
            .map(str::to_owned);
        Some(Reply::Page(cards, next))
    }

    pub fn attach(app: &Trial, root: Option<PathBuf>) {
        super::packs::attach(app, root.clone());
        let weak = app.as_weak();
        let generation = Arc::new(AtomicUsize::new(0));
        // Cursor n starts page n+1. Only opaque cursors survive a page turn.
        let cursors = Rc::new(RefCell::new(Vec::<String>::new()));
        app.on_album_request(move |page| {
            let Some(app) = weak.upgrade() else { return };
            if page < 0 || app.get_private_mode() || !app.get_album_open() {
                generation.fetch_add(1, Ordering::Relaxed);
                cursors.borrow_mut().clear();
                app.global::<crate::Packs>().invoke_reset();
                clear(&app);
                if page != -2 || app.get_private_mode() || !app.get_album_open() {
                    return;
                }
            }
            let Some(root) = root.clone() else { return };
            if app.get_album_loading() {
                return;
            }
            let approved = (page >= 0).then(|| app.get_album_origin().to_string());
            if approved.as_deref() == Some("") {
                return;
            }
            let cursor = if page > 0 {
                let Some(cursor) = cursors.borrow().get(page as usize - 1).cloned() else {
                    return;
                };
                Some(cursor)
            } else {
                None
            };
            let ticket = generation.fetch_add(1, Ordering::Relaxed) + 1;
            let live = generation.clone();
            let generation = generation.clone();
            let cursors = cursors.clone();
            let weak = weak.clone();
            app.set_album_loading(true);
            app.set_album_error(Default::default());
            let (tx, rx) = futures_channel::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(read(&root, approved.as_deref(), cursor.as_deref(), || {
                    live.load(Ordering::Relaxed) == ticket
                }));
            });
            slint::spawn_local(async move {
                let reply = rx.await.ok().flatten();
                let Some(app) = weak.upgrade() else { return };
                if generation.load(Ordering::Relaxed) != ticket
                    || app.get_private_mode()
                    || !app.get_album_open()
                {
                    return;
                }
                app.set_album_loading(false);
                match reply {
                    Some(Reply::Origin(origin)) => app.set_album_origin(origin.into()),
                    Some(Reply::Page(cards, next)) => {
                        let rows: Vec<_> = cards.into_iter().map(Card::into_row).collect();
                        app.set_album_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
                        app.set_album_more(next.is_some());
                        app.set_album_page(page);
                        app.set_album_connected(true);
                        let mut cursors = cursors.borrow_mut();
                        cursors.truncate(page as usize);
                        cursors.extend(next);
                    }
                    None if page >= 0 => app.set_album_error(
                        "앨범 불러오기 실패 · 서버 연결과 로그인 상태 확인 필요".into(),
                    ),
                    None => {}
                }
            })
            .unwrap();
        });
    }
}
