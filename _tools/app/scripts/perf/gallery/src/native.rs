#![cfg_attr(windows, windows_subsystem = "windows")]

mod audio;
mod bench;
mod captions;
mod layout;
mod library;
mod live;
mod loader;
mod media;
mod pc_check;
mod resume;
mod video;

use slint::ComponentHandle;
use std::path::PathBuf;
mod scenario;

slint::slint! { #[edition = "1.19"] export { Trial, Tile, Day } from "src/ui.slint"; }

fn main() -> Result<(), slint::PlatformError> {
    let app = Trial::new()?;
    let mut args = std::env::args_os().skip(1);
    let mode = args.next();
    let mode = mode.as_ref().and_then(|arg| arg.to_str());
    if matches!(mode, Some("--library" | "--library-check")) {
        let root = PathBuf::from(args.next().expect("absolute library directory"));
        return live::run(&app, root, mode == Some("--library-check"));
    }
    let windows = layout::attach(&app, None);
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
    loader::attach(&app, fixture, None, windows);
    match mode {
        Some("--check") => scenario::run(&app, args.next().expect("snapshot folder").into()),
        Some("--pc-check") => pc_check::run(&app, args.next().expect("snapshot folder").into()),
        Some("--resume-check") => resume::run(&app, args.next().expect("snapshot folder").into()),
        Some("--bench") => bench::run(&app, args.next().expect("report folder").into()),
        _ => {}
    }
    app.run()
}
