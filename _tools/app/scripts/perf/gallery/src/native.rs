#![cfg_attr(windows, windows_subsystem = "windows")]

mod audio;
mod bench;
mod captions;
mod loader;
mod media;
mod pc_check;
mod resume;
mod video;

use slint::{ComponentHandle, ModelRc, VecModel};
use std::{path::PathBuf, rc::Rc};
mod scenario;

slint::slint! { #[edition = "1.19"] export { Trial, Tile } from "src/ui.slint"; }

// Match the six masonry columns in the 1280 x 800 PC reference viewport.
fn layout() -> (Vec<Tile>, f32) {
    const WIDTH: f32 = 170.;
    const GAP: f32 = 4.;
    let mut bottoms = [44.0_f32; 6];
    let mut tiles = Vec::new();
    for (_, thumb) in media::PAIRS {
        // Only read JPEG dimensions for the common seven shapes. No decoded image lives in the layout.
        let (width, height) =
            image::ImageReader::with_format(std::io::Cursor::new(thumb), image::ImageFormat::Jpeg)
                .into_dimensions()
                .unwrap();
        let column = (0..bottoms.len())
            .min_by(|&a, &b| bottoms[a].total_cmp(&bottoms[b]))
            .unwrap();
        let h = WIDTH * height as f32 / width as f32;
        tiles.push(Tile {
            left: column as f32 * (WIDTH + GAP),
            top: bottoms[column],
            w: WIDTH,
            h,
        });
        bottoms[column] += h + GAP;
    }
    (tiles, bottoms.into_iter().fold(0., f32::max))
}

fn main() -> Result<(), slint::PlatformError> {
    let app = Trial::new()?;
    let (tiles, height) = layout();
    app.set_group_height(height);
    app.set_tiles(ModelRc::from(Rc::new(VecModel::from(tiles))));
    let dates: Vec<_> = (0..36)
        .map(|i| {
            let (month, day) = if i < 31 { (10, 31 - i) } else { (9, 61 - i) };
            format!(
                "{month:02}.{day:02}   {}",
                ["토", "금", "목", "수", "화", "월", "일"][i % 7]
            )
            .into()
        })
        .collect();
    app.set_days(ModelRc::from(Rc::new(VecModel::from(dates))));
    let mut args = std::env::args_os().skip(1);
    let mode = args.next();
    let mode = mode.as_ref().and_then(|arg| arg.to_str());
    let fixture = match mode {
        Some("--bench" | "--fixture") => {
            Some(PathBuf::from(args.next().expect("fixture directory")))
        }
        _ => std::env::current_exe().ok().and_then(|exe| {
            let path = exe.with_file_name("gallery-fixture-v2");
            path.join("thumbnail-1007.jpg").is_file().then_some(path)
        }),
    };
    // Preserve the all-image workload for comparison with the browser.
    if mode != Some("--bench") {
        app.set_masked_index(2);
        app.set_video_index(4);
    }
    let sound = std::env::current_exe()
        .unwrap()
        .with_file_name("gallery-sound.mp4");
    if mode == Some("--audio-check") {
        audio::check(&sound).expect("Audio check failed");
        println!("Four seconds of non-silent PCM decoded without opening a device");
        return Ok(());
    }
    app.set_has_sound(cfg!(windows) && sound.is_file());
    let clip = if app.get_has_sound() {
        sound
    } else {
        sound.with_file_name("gallery-clip.mp4")
    };
    let _playback = video::attach(&app, clip);
    captions::attach(&app);
    loader::attach(&app, fixture);
    match mode {
        Some("--check") => scenario::run(&app, args.next().expect("snapshot folder").into()),
        Some("--pc-check") => pc_check::run(&app, args.next().expect("snapshot folder").into()),
        Some("--resume-check") => resume::run(&app, args.next().expect("snapshot folder").into()),
        Some("--bench") => bench::run(&app, args.next().expect("report folder").into()),
        _ => {}
    }
    app.run()
}
