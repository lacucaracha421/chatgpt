//! Native gallery layout and viewport preload ranges.
use super::{library::Item, media, Day, Tile, Trial};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::RefCell, ops::Range, rc::Rc, sync::Arc};

pub type Windows = Rc<RefCell<Vec<Range<usize>>>>;

#[derive(Clone)]
pub enum Images {
    Sample(Arc<Vec<usize>>),
    Catalog(Arc<Vec<Item>>),
}

type Row = (String, u32, u32);
const GAP: f32 = 4.;
const DATE_HEADING: f32 = 44.;

fn ratio(row: &Row) -> f32 {
    row.1 as f32 / row.2 as f32
}

fn masonry(rows: &[Row], header: f32, columns: usize, width: f32) -> (Vec<Tile>, f32) {
    let mut bottoms = vec![header; columns];
    let mut tiles = Vec::with_capacity(rows.len());
    for (_, w, h) in rows {
        let col = (0..columns)
            .min_by(|&a, &b| bottoms[a].total_cmp(&bottoms[b]))
            .unwrap();
        let h = width * *h as f32 / *w as f32;
        tiles.push(Tile {
            left: col as f32 * (width + GAP),
            top: bottoms[col],
            w: width,
            h,
        });
        bottoms[col] += h + GAP;
    }
    (tiles, bottoms.into_iter().fold(0., f32::max))
}

// As in assets/justifiedRows.ts, fill rows to the right edge. Preserve
// the target height of a final row that would fill less than 90%.
fn justified(rows: &[Row], header: f32, width: f32, target: f32) -> (Vec<Tile>, f32) {
    let mut tiles = Vec::with_capacity(rows.len());
    let mut top = header;
    let mut start = 0;
    while start < rows.len() {
        let mut sum = 0.;
        let mut end = start;
        while end < rows.len() && GAP * ((end - start) as f32) < width {
            sum += ratio(&rows[end]);
            end += 1;
            if sum * target + GAP * (end - start - 1) as f32 >= width {
                break;
            }
        }
        let gaps = GAP * (end - start - 1) as f32;
        let h = if end == rows.len() && sum * target + gaps < width * 0.9 {
            target
        } else {
            (width - gaps) / sum
        };
        let mut left = 0.;
        for row in &rows[start..end] {
            let w = h * ratio(row);
            tiles.push(Tile { left, top, w, h });
            left += w + GAP;
        }
        top += h + GAP;
        start = end;
    }
    (tiles, top)
}

// Pin the leading visible item across density and layout switches, even
// when its new date group or virtual block has a different start index.
fn anchor(app: &Trial) -> Option<(usize, f32)> {
    // Toggling headings at the very top should leave the first heading visible.
    if app.get_offset() <= 0. {
        return None;
    }
    let day = app.get_days().row_data(app.get_day() as usize)?;
    let y = app.get_offset() - day.top;
    let lead = y.max(day.tiles.row_data(0)?.top);
    let (index, tile) = day
        .tiles
        .iter()
        .enumerate()
        .filter(|(_, tile)| tile.top <= lead && tile.top + tile.h + GAP >= y)
        .min_by(|(_, a), (_, b)| (a.top - y).abs().total_cmp(&(b.top - y).abs()))?;
    let delta = y - tile.top;
    Some((
        day.first as usize + index,
        if delta < 0. {
            delta
        } else {
            (delta / tile.h).min(1.)
        },
    ))
}

impl Images {
    fn rows(&self) -> Vec<Row> {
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
    // Use the same representative aspect ratio as assets/galleryCount.ts.
    let sample = &rows[..rows.len().min(120)];
    let mean = sample
        .iter()
        .map(|row| ratio(row).clamp(0.25, 4.))
        .sum::<f32>()
        / sample.len().max(1) as f32;
    let windows = Windows::default();
    let ranges = windows.clone();
    let weak = app.as_weak();
    app.set_total(rows.len() as i32);
    app.on_reflow(move |width, height| {
        let app = weak.unwrap();
        let anchor = anchor(&app);
        let available = (width - 34.).max(1.);
        let columns = app.get_columns().clamp(3, 12) as usize;
        let tile_width = ((available + GAP) / columns as f32 - GAP).max(1.);
        let target = (tile_width / mean.max(0.25)).max(1.);
        let show_dates = app.get_show_dates();
        let header = if show_dates { DATE_HEADING } else { 0. };
        let mut days = Vec::new();
        let mut first = 0;
        let mut top = 0.;
        while first < rows.len() {
            let label = &rows[first].0;
            let end = if show_dates {
                first
                    + rows[first..]
                        .iter()
                        .take_while(|item| item.0 == *label)
                        .count()
            } else {
                // Limit mounted tiles when the visible list has no date breaks.
                (first + 84).min(rows.len())
            };
            let (tiles, height) = if app.get_justified() {
                justified(&rows[first..end], header, available, target)
            } else {
                masonry(&rows[first..end], header, columns, tile_width.round())
            };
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
                let end =
                    (tops.partition_point(|t| *t < day.top + day.height + height) + 1).max(i + 3);
                days[i.saturating_sub(1)].first as usize
                    ..days.get(end).map_or(rows.len(), |g| g.first as usize)
            })
            .collect();
        let offset = anchor
            .and_then(|(index, frac)| {
                let i = days.partition_point(|day| day.first as usize <= index);
                let day = days.get(i.checked_sub(1)?)?;
                let tile = day.tiles.row_data(index - day.first as usize)?;
                let delta = if frac < 0. { frac } else { frac * tile.h };
                Some(day.top + (tile.top + delta).max(0.))
            })
            .unwrap_or(0.);
        app.on_day_at(move |offset| {
            tops.partition_point(|t| *t <= offset).saturating_sub(1) as i32
        });
        app.set_total_height(top);
        app.set_days(ModelRc::from(Rc::new(VecModel::from(days))));
        app.invoke_scroll_to(offset);
    });
    app.set_days(ModelRc::default());
    app.invoke_reflow(app.get_grid_width(), app.get_grid_height());
    windows
}
