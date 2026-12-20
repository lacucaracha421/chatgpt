//! Native gallery layout and viewport preload ranges.
use super::{details, library::Item, media, Day, Tile, Trial};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::RefCell, ops::Range, rc::Rc, sync::Arc};

pub type Windows = Rc<RefCell<Vec<Range<usize>>>>;

#[derive(Clone)]
pub enum Images {
    Sample(Arc<Vec<usize>>),
    Catalog(Catalog),
}

// A browse session only appends rows. The viewer, sidebar and workers keep
// their indices and share the same catalog until the query is replaced.
pub type Catalog = Arc<std::sync::RwLock<Vec<Item>>>;

impl Images {
    pub fn catalog(items: Vec<Item>) -> Self {
        Self::Catalog(Arc::new(std::sync::RwLock::new(items)))
    }
}

struct Row {
    label: String,
    short_date: String,
    weekday: &'static str,
    ratio: f32,
}
const WEEKDAYS: [&str; 7] = ["일", "월", "화", "수", "목", "금", "토"];
const GAP: f32 = 4.;
const DATE_HEADING: f32 = 44.;

fn masonry(rows: &[Row], header: f32, columns: usize, width: f32) -> (Vec<Tile>, f32) {
    let mut bottoms = vec![header; columns];
    let mut tiles = Vec::with_capacity(rows.len());
    for row in rows {
        let col = (0..columns)
            .min_by(|&a, &b| bottoms[a].total_cmp(&bottoms[b]))
            .unwrap();
        let h = width / row.ratio;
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

// A single date that fits at the target height can share its row with
// another date. The 90% completion rule applies to ordinary final rows.
fn justified(rows: &[Row], header: f32, width: f32, target: f32) -> (Vec<Tile>, f32) {
    let mut tiles = Vec::with_capacity(rows.len());
    let mut top = header;
    let mut start = 0;
    while start < rows.len() {
        let mut sum = 0.;
        let mut end = start;
        while end < rows.len() && GAP * ((end - start) as f32) < width {
            sum += rows[end].ratio;
            end += 1;
            if sum * target + GAP * (end - start - 1) as f32 >= width {
                break;
            }
        }
        let gaps = GAP * (end - start - 1) as f32;
        let natural = sum * target + gaps;
        let packable = header > 0. && start == 0 && natural <= width;
        let h = if end == rows.len() && (packable || natural < width * 0.9) {
            target
        } else {
            (width - gaps) / sum
        };
        let mut left = 0.;
        for row in &rows[start..end] {
            let w = h * row.ratio;
            tiles.push(Tile { left, top, w, h });
            left += w + GAP;
        }
        top += h + GAP;
        start = end;
    }
    (tiles, top)
}

// Keep one Day per heading for navigation. A band is the set of days
// sharing a vertical span, which must mount and preload together.
#[derive(Default, Clone, Copy)]
struct Band {
    top: f32,
    first_day: usize,
    first_item: usize,
}

fn arrange(
    rows: &[Row],
    origin: Band,
    available: f32,
    columns: usize,
    mean: f32,
    show_dates: bool,
    equal_height: bool,
) -> (Vec<Day>, Vec<Band>, f32) {
    let tile_width = ((available + GAP) / columns as f32 - GAP).max(1.);
    let target = (tile_width / mean.max(0.25)).max(1.);
    let mut date_end = 0;
    let mut days = Vec::new();
    let mut bands: Vec<Band> = Vec::new();
    let mut first = origin.first_item;
    let mut top = origin.top;
    let mut bottom = origin.top;
    let mut left = 0.;
    let mut used_columns = 0;
    while first < rows.len() {
        let heading = &rows[first];
        // Even an entire import on one day must not mount or decode every tile.
        // Continue the date in virtual blocks, with a single heading and count.
        let first_block = show_dates && first >= date_end;
        if first_block {
            date_end = first
                + rows[first..]
                    .iter()
                    .take_while(|item| item.label == heading.label)
                    .count();
        }
        let header = if first_block { DATE_HEADING } else { 0. };
        let end = (first + 84).min(if show_dates { date_end } else { rows.len() });
        let group = &rows[first..end];
        let span = columns.min(group.len());
        let (mut tiles, height, width, wrap) = if equal_height {
            let (tiles, height) = justified(group, header, available, target);
            let last = tiles.last().unwrap();
            let width = if last.top == header {
                last.left + last.w
            } else {
                available
            };
            (tiles, height, width, left + width > available)
        } else {
            let (tiles, height) = masonry(group, header, span, tile_width);
            let width = span as f32 * (tile_width + GAP) - GAP;
            (tiles, height, width, used_columns + span > columns)
        };
        if !first_block || wrap || bands.is_empty() {
            top = bottom;
            left = 0.;
            used_columns = 0;
            bands.push(Band {
                top,
                first_day: days.len(),
                first_item: first,
            });
        }
        for tile in &mut tiles {
            tile.left += left;
        }
        days.push(Day {
            date_count: if first_block {
                (date_end - first) as i32
            } else {
                0
            },
            label: heading.label.as_str().into(),
            short_date: heading.short_date.as_str().into(),
            weekday: heading.weekday.into(),
            top,
            left,
            width,
            height,
            first: first as i32,
            tiles: ModelRc::from(Rc::new(VecModel::from(tiles))),
        });
        bottom = bottom.max(top + height);
        used_columns += span;
        left += width + if equal_height { GAP * 4. } else { GAP };
        first = end;
    }
    for (i, band) in bands.iter().enumerate() {
        let end = bands.get(i + 1);
        let stop = end.map_or(days.len(), |b| b.first_day);
        let height = end.map_or(bottom, |b| b.top) - band.top;
        for day in &mut days[band.first_day..stop] {
            day.height = height;
        }
    }
    for band in &mut bands {
        band.first_day += origin.first_day;
    }
    (days, bands, bottom)
}

// Pin the leading visible item across density and layout switches, even
// when its new date group or virtual block has a different start index.
pub(super) fn anchor(app: &Trial) -> Option<(usize, f32)> {
    // Toggling headings at the very top should leave the first heading visible.
    if app.get_offset() <= 0. {
        return None;
    }
    // The first date may have scrolled out while a taller neighbor is visible.
    let days = app.get_days();
    let first = app.get_day() as usize;
    let y = app.get_offset() - days.row_data(first)?.top;
    let end = app.invoke_day_end_at(app.get_offset()) as usize;
    let (index, tile) = (first..end).find_map(|i| {
        let day = days.row_data(i)?;
        let lead = y.max(day.tiles.row_data(0)?.top);
        let (index, tile) = day
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, tile)| tile.top <= lead && tile.top + tile.h + GAP >= y)
            .min_by(|(_, a), (_, b)| (a.top - y).abs().total_cmp(&(b.top - y).abs()))?;
        Some((day.first as usize + index, tile))
    })?;
    let delta = y - tile.top;
    Some((
        index,
        if delta < 0. {
            delta
        } else {
            (delta / tile.h).min(1.)
        },
    ))
}

fn catalog_row(item: &Item) -> Row {
    Row {
        label: item.day.replace('-', "."),
        short_date: details::date(&item.day, &item.current_year),
        weekday: if item.weekday == "오늘" {
            "오늘"
        } else {
            item.weekday
                .parse::<usize>()
                .ok()
                .and_then(|i| WEEKDAYS.get(i))
                .copied()
                .unwrap_or("")
        },
        ratio: item.width as f32 / item.height as f32,
    }
}

impl Images {
    fn rows(&self) -> Vec<Row> {
        match self {
            Self::Catalog(items) => items.read().unwrap().iter().map(catalog_row).collect(),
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
                        let weekday = WEEKDAYS[6 - i % 7];
                        let (width, height) = dimensions[id % dimensions.len()];
                        Row {
                            label: format!("{month:02}.{day:02}   {weekday}"),
                            short_date: format!("{month}.{day}"),
                            weekday,
                            ratio: width as f32 / height as f32,
                        }
                    })
                    .collect()
            }
        }
    }
}

fn update_windows(
    ranges: &Windows,
    bands: &[Band],
    revisit: usize,
    height: f32,
    bottom: f32,
    count: usize,
    items: usize,
) {
    let mut preload = ranges.borrow_mut();
    preload.truncate(bands.get(revisit).map_or(0, |b| b.first_day));
    for i in revisit..bands.len() {
        let next = bands.get(i + 1);
        let limit = next.map_or(bottom, |b| b.top) + height;
        let end = (bands.partition_point(|b| b.top < limit) + 1).max(i + 3);
        let range =
            bands[i.saturating_sub(1)].first_item..bands.get(end).map_or(items, |b| b.first_item);
        preload.resize(next.map_or(count, |b| b.first_day), range);
    }
}

pub fn attach(app: &Trial, images: &Images) -> Windows {
    let windows = Windows::default();
    let model = Rc::new(VecModel::<Day>::default());
    app.set_days(ModelRc::from(model.clone()));
    let layout = Rc::new(RefCell::new(Vec::<Band>::new()));
    let starts = layout.clone();
    app.on_day_at(move |offset| {
        let bands = starts.borrow();
        let i = bands.partition_point(|b| b.top <= offset).saturating_sub(1);
        bands.get(i).map_or(0, |b| b.first_day as i32)
    });
    let ends = layout.clone();
    let days = model.clone();
    app.on_day_end_at(move |offset| {
        let bands = ends.borrow();
        let next = bands.partition_point(|b| b.top <= offset);
        bands.get(next).map_or(days.row_count(), |b| b.first_day) as i32
    });

    let images = images.clone();
    let rows = images.rows();
    // Use the same representative aspect ratio as assets/galleryCount.ts.
    let sample = &rows[..rows.len().min(120)];
    let mean = sample
        .iter()
        .map(|row| row.ratio.clamp(0.25, 4.))
        .sum::<f32>()
        / sample.len().max(1) as f32;
    let ranges = windows.clone();
    let weak = app.as_weak();
    app.set_total(rows.len() as i32);
    let cache = RefCell::new(rows);
    let geometry = std::cell::Cell::new(None);
    app.on_reflow(move |width, height| {
        let app = weak.unwrap();
        let mut rows = cache.borrow_mut();
        let old_count = rows.len();
        if let Images::Catalog(items) = &images {
            let items = items.read().unwrap();
            rows.extend(items[old_count..].iter().map(catalog_row));
        }
        let shape = (
            width,
            app.get_columns(),
            app.get_show_dates(),
            app.get_justified(),
        );
        let previous = geometry.replace(Some((shape, height)));
        let unchanged = previous.is_some_and(|(key, _)| key == shape);
        let extending = rows.len() > old_count && unchanged;
        // A shelf changes the viewport, not the position of any tile.
        // Preserve mounted rows and only update the preload range.
        if unchanged && rows.len() == old_count {
            if previous != Some((shape, height)) {
                update_windows(
                    &ranges,
                    &layout.borrow(),
                    0,
                    height,
                    app.get_total_height(),
                    model.row_count(),
                    rows.len(),
                );
                app.invoke_scroll_to(app.get_scroll_position());
            }
            return;
        }
        let anchor = if extending { None } else { anchor(&app) };
        let mut bands = layout.borrow_mut();
        // The last date may gain more pictures or share its row with a
        // neighbor. Keep all earlier rows and their mounted tiles intact.
        let mut keep = 0;
        if extending {
            keep = bands.len().saturating_sub(1);
            while keep > 0
                && app.get_show_dates()
                && model
                    .row_data(bands[keep].first_day)
                    .is_some_and(|d| d.date_count == 0)
            {
                keep -= 1;
            }
        }
        let origin = bands.get(keep).copied().unwrap_or_default();
        bands.truncate(keep);
        // Match the gallery's 16 px inset on both sides. Fractional tile
        // widths must still fill the entire row at every column count.
        let available = (width - 32.).max(1.);
        let columns = app.get_columns().clamp(3, 12) as usize;
        let (days, suffix, bottom) = arrange(
            &rows,
            origin,
            available,
            columns,
            mean,
            app.get_show_dates(),
            app.get_justified(),
        );
        // Revisit the preceding windows whose lookahead enters the suffix.
        let revisit = bands
            .partition_point(|b| b.top < origin.top - height)
            .saturating_sub(3);
        bands.extend(suffix);
        let count = origin.first_day + days.len();
        update_windows(&ranges, &bands, revisit, height, bottom, count, rows.len());
        drop(bands);
        app.set_total_height(bottom);
        if extending {
            super::bench::ARRANGED.set(rows.len() - origin.first_item);
            let mut tail = days.into_iter();
            for i in origin.first_day..model.row_count().min(count) {
                model.set_row_data(i, tail.next().unwrap());
            }
            while model.row_count() > count {
                model.remove(count);
            }
            model.extend(tail);
            app.set_total(rows.len() as i32);
            return;
        }
        let offset = anchor
            .and_then(|(index, frac)| {
                let i = days.partition_point(|day| day.first as usize <= index);
                let day = days.get(i.checked_sub(1)?)?;
                let tile = day.tiles.row_data(index - day.first as usize)?;
                let delta = if frac < 0. { frac } else { frac * tile.h };
                Some(day.top + (tile.top + delta).max(0.))
            })
            .unwrap_or(0.);
        model.set_vec(days);
        if rows.len() > old_count {
            app.set_total(rows.len() as i32);
        }
        let shelf = app.get_scroll_position().min(app.get_shelf_span());
        app.invoke_scroll_to(shelf + offset);
    });
    app.invoke_reflow(app.get_grid_width(), app.get_layout_height());
    windows
}
