//! Layout uses the same masonry geometry for generated and catalog images.
use super::{library::Item, media, Day, Tile, Trial};
use slint::{ModelRc, VecModel};
use std::{ops::Range, rc::Rc, sync::Arc};

pub type Windows = Arc<Vec<Range<usize>>>;

pub fn attach(app: &Trial, items: Option<&[Item]>) -> Windows {
    let sample: Vec<_> = media::PAIRS
        .iter()
        .map(|(_, thumb)| {
            image::ImageReader::with_format(std::io::Cursor::new(thumb), image::ImageFormat::Jpeg)
                .into_dimensions()
                .unwrap()
        })
        .collect();
    let count = items.map_or(36 * sample.len(), <[Item]>::len);
    let mut days = Vec::new();
    let mut first = 0;
    let mut top = 0.;
    while first < count {
        let (label, end) = if let Some(items) = items {
            let date = &items[first].day;
            let size = items[first..]
                .iter()
                .take_while(|item| item.day == *date)
                .count();
            (date.replace('-', "."), first + size)
        } else {
            let i = days.len();
            let (month, day) = if i < 31 { (10, 31 - i) } else { (9, 61 - i) };
            (
                format!(
                    "{month:02}.{day:02}   {}",
                    ["토", "금", "목", "수", "화", "월", "일"][i % 7]
                ),
                first + sample.len(),
            )
        };
        let mut bottoms = [44.0_f32; 6];
        let mut tiles = Vec::with_capacity(end - first);
        for index in first..end {
            let (width, height) = items.map_or_else(
                || sample[index % sample.len()],
                |items| (items[index].width, items[index].height),
            );
            let column = (0..6)
                .min_by(|&a, &b| bottoms[a].total_cmp(&bottoms[b]))
                .unwrap();
            let h = 170. * height as f32 / width as f32;
            tiles.push(Tile {
                left: column as f32 * 174.,
                top: bottoms[column],
                w: 170.,
                h,
            });
            bottoms[column] += h + 4.;
        }
        let height = bottoms.into_iter().fold(0., f32::max);
        days.push(Day {
            label: label.into(),
            top,
            height,
            first: first as i32,
            tiles: ModelRc::from(Rc::new(VecModel::from(tiles))),
        });
        top += height;
        first = end;
    }
    let tops: Vec<_> = days.iter().map(|day| day.top).collect();
    let mut windows = Vec::new();
    for (i, day) in days.iter().enumerate() {
        // Include the preceding group and enough short days to cover the next viewport.
        let end = (tops.partition_point(|top| *top < day.top + day.height + 713.) + 1).max(i + 3);
        windows.push(
            days[i.saturating_sub(1)].first as usize
                ..days.get(end).map_or(count, |g| g.first as usize),
        );
    }
    app.on_day_at(move |offset| tops.partition_point(|t| *t <= offset).saturating_sub(1) as i32);
    app.set_total(count as i32);
    app.set_total_height(top);
    app.set_days(ModelRc::from(Rc::new(VecModel::from(days))));
    Arc::new(windows)
}
