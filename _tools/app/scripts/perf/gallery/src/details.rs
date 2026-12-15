//! Read-only fields for the same selected item in the gallery and viewer.
use super::{library::Item, media, Detail};
use slint::{ModelExt, ModelRc, VecModel};
use std::{path::PathBuf, rc::Rc};

pub(super) fn size(bytes: u64) -> String {
    let mut amount = bytes as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if amount < 1024. || unit == "TB" {
            let decimals = usize::from(unit != "B" && amount < 100.);
            return format!("{amount:.decimals$} {unit}");
        }
        amount /= 1024.;
    }
    unreachable!()
}

// SQLite already localized timestamps. Calendar dates retain their precision.
pub(super) fn date(value: &str, year: &str) -> String {
    if value.is_empty() {
        return "—".into();
    }
    let (day, time) = value.split_at(value.find(' ').unwrap_or(value.len()));
    let mut parts = day.split('-');
    let (Some(y), Some(m), Some(d)) = (parts.next(), parts.next(), parts.next()) else {
        return day.replace('-', ".");
    };
    let prefix = if y == year {
        String::new()
    } else {
        format!("{y}.")
    };
    format!(
        "{prefix}{}.{}{time}",
        m.trim_start_matches('0'),
        d.trim_start_matches('0')
    )
}

pub fn duration(ms: u64) -> String {
    let secs = ms / 1000;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn catalog(row: &Item) -> Detail {
    let handle = row.handle.trim().trim_start_matches('@');
    let account = if handle.bytes().all(|b| b.is_ascii_digit()) {
        handle.to_owned()
    } else {
        format!("@{handle}")
    };
    let artist = match (row.creator.trim(), account.as_str()) {
        ("", "") => "작가 미상",
        ("", name) => name,
        (name, _) => name,
    };
    let source = match row.import_source.as_str() {
        "direct" => "직접 추가",
        "browser_extension" => "브라우저 확장",
        "metadata_import" => "메타데이터 가져오기",
        "legacy_lakomics" => "구버전 Lakomics 이전",
        _ => "—",
    };
    let mut file = format!("{}×{} · {}", row.width, row.height, size(row.byte_size));
    if let Some(ms) = row.duration_ms {
        file.push_str(" · ");
        file.push_str(&duration(ms));
    }
    Detail {
        artist: artist.into(),
        handle: if account.is_empty() && row.creator.trim().is_empty() {
            "계정 정보 없음".into()
        } else {
            account.into()
        },
        published: date(&row.published, &row.current_year).into(),
        file: file.into(),
        collected: format!("{} · {source}", date(&row.collected, &row.current_year)).into(),
        filename: row.filename.as_str().into(),
        kind: if row.duration_ms.is_some() {
            "영상"
        } else {
            "이미지"
        }
        .into(),
    }
}

// Resolve only the selected fixture's size. Sorting and filtering preserve its original ID.
pub fn samples(
    ids: &[usize],
    fixture: Option<PathBuf>,
    bench: bool,
    sound: bool,
) -> ModelRc<Detail> {
    let rows = VecModel::from(ids.to_vec()).map(move |id| {
        let video = !bench && id == 4;
        let group = id / media::PAIRS.len();
        let (month, day) = if group < 31 {
            (10, 31 - group)
        } else {
            (9, 61 - group)
        };
        let (filename, dimensions, bytes) = if video {
            let name = if sound {
                "gallery-sound.mp4"
            } else {
                "gallery-clip.mp4"
            };
            let bytes = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.with_file_name(name).metadata().ok())
                .map(|meta| meta.len());
            (name.to_owned(), "1280×720".into(), bytes)
        } else {
            let name = format!("asset-{id}.jpg");
            let original = media::PAIRS[id % media::PAIRS.len()].0;
            let (w, h) = image::ImageReader::with_format(
                std::io::Cursor::new(original),
                image::ImageFormat::Jpeg,
            )
            .into_dimensions()
            .unwrap();
            // gallery-fixture generates originals at twice the embedded pair size.
            let scale = if fixture.is_some() { 2 } else { 1 };
            let bytes = match &fixture {
                Some(dir) => dir.join(&name).metadata().ok().map(|meta| meta.len()),
                None => Some(original.len() as u64),
            };
            (name, format!("{}×{}", w * scale, h * scale), bytes)
        };
        let mut file = dimensions;
        if let Some(bytes) = bytes {
            file.push_str(&format!(" · {}", size(bytes)));
        }
        if video {
            file.push_str(" · 0:04");
        }
        Detail {
            artist: super::places::artist(id).into(),
            handle: "테스트 자료".into(),
            published: "—".into(),
            file: file.into(),
            collected: format!("{month}.{day} · 직접 추가").into(),
            filename: filename.into(),
            kind: if video { "영상" } else { "이미지" }.into(),
        }
    });
    ModelRc::from(Rc::new(rows))
}
