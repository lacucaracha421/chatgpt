//! A recommendation occupies the regular reader without changing the user's
//! manga tab or clearing the recommendation strip underneath it.
use super::*;

pub(super) fn attach(app: &Trial, state: Rc<RefCell<State>>, root: Option<PathBuf>) {
    let weak = app.as_weak();
    app.global::<Comics>().on_open_pick(move |key| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        if app.get_comics_open()
            || app.get_private_mode()
            || !app.get_home_open()
            || app.get_pick_mode() != 0
            || app.get_pick_loading()
            || ui.get_pick_reader()
        {
            return;
        }
        // The cache guard compares an absolute canonical path. Match the
        // regular catalog reader even when the shortcut uses a DOS path.
        let Some(root) = root
            .as_deref()
            .and_then(|p| crate::library::local_root(p).ok())
        else {
            return;
        };
        let Some(row) = app
            .get_manga_rows()
            .iter()
            .find(|r| r.id == key && r.pages > 0)
        else {
            return;
        };
        let Some(id) = key
            .strip_prefix("manga:kHentai:")
            .and_then(|s| s.parse::<i64>().ok())
            .filter(|id| *id > 0)
        else {
            return;
        };
        let card = Card {
            pages: row.pages,
            marked: row.marked,
            title: row.title.to_string(),
            subtitle: row.info.to_string(),
            meta: row.detail.to_string(),
            group: String::new(),
            versions: 1,
            saved_other: false,
            language: String::new(),
            media: Media::Catalog(root, id, String::new()),
        };
        let mut t = tile(&card, true);
        t.cover = row.cover;
        ui.invoke_session(false);
        let mut data = state.borrow_mut();
        data.tiles = Rc::new(VecModel::from(vec![t]));
        data.cards.push(card);
        ui.set_pick_reader(true);
        ui.set_rows(data.tiles.clone().into());
        ui.set_selected(0);
        ui.set_pages(row.pages);
        drop(data);
        ui.invoke_read(if row.last_page > 0 && row.last_page <= row.pages {
            row.last_page - 1
        } else {
            0
        });
    });
}

#[cfg(feature = "home-account")]
mod positions {
    use super::*;
    use crate::asset_actions::Library;

    struct Place {
        key: String,
        page: i32,
        pages: i32,
    }
    type Pending = Rc<RefCell<VecDeque<Place>>>;

    // Keep one write in flight. Rapid turns can replace a queued position for
    // the same edition, while closing the reader does not lose the last turn.
    fn flush(app: &Trial, db: Rc<Library>, pending: Pending) {
        let next = pending.borrow_mut().pop_front();
        let ui = app.global::<Comics>();
        ui.set_position_saving(next.is_some());
        let Some(place) = next else { return };
        let key = place.key.clone();

        let store = db.clone();
        db.catalog_write(
            app,
            move |editor| {
                let id = place.key.parse::<u64>().map_err(|_| "작품 번호 오류")?;
                editor
                    .inner
                    .save_catalog_position(id, place.page as u32, place.pages as u32)
                    .map_err(|_| "읽은 위치 저장 실패")
            },
            move |app, result| {
                let ui = app.global::<Comics>();
                if !app.get_private_mode() && app.get_pick_mode() == 0 {
                    if ui.get_pick_reader()
                        && ui
                            .get_rows()
                            .row_data(0)
                            .is_some_and(|r| r.work_id == key.as_str())
                    {
                        if result.is_err() {
                            ui.set_notice("읽은 위치 저장 실패".into());
                        } else if ui.get_notice() == "읽은 위치 저장 실패" {
                            ui.set_notice(Default::default());
                        }
                    }
                }
                flush(&app, store, pending);
            },
        );
    }

    pub(crate) fn bind_positions(app: &Trial, db: Rc<Library>) {
        let weak = app.as_weak();
        let pending = Pending::default();
        app.global::<Comics>()
            .on_remember_pick(move |key, page, pages| {
                let app = weak.unwrap();
                let ui = app.global::<Comics>();
                if app.get_private_mode()
                    || !ui.get_pick_reader()
                    || !ui.get_editable()
                    || page <= 0
                    || page > pages
                {
                    return;
                }
                let id = format!("manga:kHentai:{key}");
                let rows = app.get_manga_rows();
                let Some((i, mut row)) = rows.iter().enumerate().find(|(_, r)| r.id == id.as_str())
                else {
                    return;
                };
                row.pages = pages;
                row.last_page = page;
                rows.set_row_data(i, row);
                pending.borrow_mut().retain(|p| p.key != key.as_str());
                pending.borrow_mut().push_back(Place {
                    key: key.to_string(),
                    page,
                    pages,
                });
                if !ui.get_position_saving() {
                    flush(&app, db.clone(), pending.clone());
                }
            });
    }
}
#[cfg(feature = "home-account")]
pub(crate) use positions::bind_positions;
