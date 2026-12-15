//! Shared six-column reference layout with additional columns on larger windows.
use super::{library::Item, media, Day, Tile, Trial};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::RefCell, ops::Range, rc::Rc, sync::Arc};

pub type Windows = Rc<RefCell<Vec<Range<usize>>>>;

#[derive(Clone)]
pub enum Images {
    Sample(Arc<Vec<usize>>),
    Catalog(Arc<Vec<Item>>),
}

impl Images {
    fn rows(&self) -> Vec<(String, u32, u32)> {
        match self {
            Self::Catalog(items) => items
                .iter()
                .map(|item| (item.day.replace('-', "."), item.width, item.height))
                .collect(),
            Self::Sample(ids) => {
                let dimensions: Vec<_> = media::PAIRS
                    .iter()
                    .map(|(_, thumb)| {
                        image::ImageReader::with_format(
                            std::io::Cursor::new(thumb),
                            image::ImageFormat::Jpeg,
                        )
                        .into_dimensions()
                        .unwrap()
                    })
                    .collect();
                ids.iter()
                    .map(|&id| {
                        let i = id / dimensions.len();
                        let (month, day) = if i < 31 { (10, 31 - i) } else { (9, 61 - i) };
                        let label = format!(
                            "{month:02}.{day:02}   {}",
                            ["토", "금", "목", "수", "화", "월", "일"][i % 7]
                        );
                        let (width, height) = dimensions[id % dimensions.len()];
                        (label, width, height)
                    })
                    .collect()
            }
        }
    }
}

pub fn attach(app: &Trial, images: &Images) -> Windows {
    let rows = images.rows();
    let windows = Windows::default();
    let ranges = windows.clone();
    let weak = app.as_weak();
    app.set_total(rows.len() as i32);
    app.on_reflow(move |width, height| {
        let app = weak.unwrap();
        let anchor = app.get_days().row_data(app.get_day() as usize).map(|day| {
            (
                app.get_day() as usize,
                (app.get_offset() - day.top) / day.height,
            )
        });
        let available = (width - 242.).max(718.);
        let columns = ((available + 4.) / 174.).round().max(4.) as usize;
        let tile_width = ((available + 4.) / columns as f32 - 4.).round();
        let mut days = Vec::new();
        let mut first = 0;
        let mut top = 0.;
        while first < rows.len() {
            let label = &rows[first].0;
            let end = first
                + rows[first..]
                    .iter()
                    .take_while(|item| item.0 == *label)
                    .count();
            let mut bottoms = vec![44.0_f32; columns];
            let mut tiles = Vec::with_capacity(end - first);
            for (_, w, h) in &rows[first..end] {
                let col = (0..columns)
                    .min_by(|&a, &b| bottoms[a].total_cmp(&bottoms[b]))
                    .unwrap();
                let h = tile_width * *h as f32 / *w as f32;
                tiles.push(Tile {
                    left: col as f32 * (tile_width + 4.),
                    top: bottoms[col],
                    w: tile_width,
                    h,
                });
                bottoms[col] += h + 4.;
            }
            let height = bottoms.into_iter().fold(0., f32::max);
            days.push(Day {
                label: label.as_str().into(),
                top,
                height,
                first: first as i32,
                tiles: ModelRc::from(Rc::new(VecModel::from(tiles))),
            });
            top += height;
            first = end;
        }
        let tops: Vec<_> = days.iter().map(|day| day.top).collect();
        *ranges.borrow_mut() = days
            .iter()
            .enumerate()
            .map(|(i, day)| {
                let end = (tops.partition_point(|t| *t < day.top + day.height + height - 87.) + 1)
                    .max(i + 3);
                days[i.saturating_sub(1)].first as usize
                    ..days.get(end).map_or(rows.len(), |g| g.first as usize)
            })
            .collect();
        let offset = anchor
            .and_then(|(i, frac)| days.get(i).map(|d| d.top + frac * d.height))
            .unwrap_or(0.);
        app.on_day_at(move |offset| {
            tops.partition_point(|t| *t <= offset).saturating_sub(1) as i32
        });
        app.set_total_height(top);
        app.set_days(ModelRc::from(Rc::new(VecModel::from(days))));
        app.invoke_scroll_to(offset);
    });
    app.set_days(ModelRc::default());
    app.invoke_reflow(app.get_view_width(), app.get_view_height());
    windows
}
