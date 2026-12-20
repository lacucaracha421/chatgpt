//! Use the same recordings and non-repeating sets as the collection viewer.
use super::{Rc, RefCell, Shell, State, Trial};
use slint::ComponentHandle;
use std::{
    sync::mpsc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

macro_rules! clips {
    ($prefix:literal, $($n:literal),+) => {
        &[$(include_bytes!(concat!("../../../_tools/app/src/collections/case/sounds/",$prefix,"-",$n,".mp3")) as &[u8]),+]
    }
}

const SETS: [&[&[u8]]; 5] = [
    clips!("switch-open", 1, 2, 3),
    clips!("switch-close", 1, 2, 3, 4, 5, 6, 7),
    clips!("steel-open", 1, 2, 3),
    clips!("steel-close", 1, 2),
    clips!("book-open", 1, 2),
];

pub(super) fn attach(app: &Trial, state: Rc<RefCell<State>>) {
    let mut previous = [None; SETS.len()];
    let weak = app.as_weak();
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || playback(rx));
    app.on_case_sound(move |open| {
        let app = weak.unwrap();
        if !app.get_case_sounds()
            || !app.get_work_dialog()
            || app.get_private_mode()
            || !app.window().is_visible()
        {
            return;
        }
        let card = matches!(state.borrow().shell, Shell::Switch);
        let slot = if app.get_work_info().kind == "만화" {
            4
        } else {
            usize::from(!card) * 2 + usize::from(!open)
        };
        let clips = SETS[slot];
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos() as usize;
        let last = previous[slot];
        let mut index = seed % (clips.len() - usize::from(last.is_some()));
        if last.is_some_and(|n| index >= n) {
            index += 1;
        }
        previous[slot] = Some(index);
        let _ = tx.try_send(clips[index]);
    });
}

#[cfg(windows)]
fn playback(rx: mpsc::Receiver<&'static [u8]>) {
    while let Ok(first) = rx.recv() {
        let Ok(player) = lite_player::SoundPlayer::new() else {
            continue;
        };
        player.play(first);
        while let Ok(clip) = rx.recv_timeout(Duration::from_secs(15)) {
            player.play(clip);
        }
    }
}

#[cfg(not(windows))]
fn playback(rx: mpsc::Receiver<&'static [u8]>) {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    for clip in rx {
        if let Ok(mut player) = Command::new("mpv")
            .args([
                "--no-config",
                "--no-video",
                "--no-terminal",
                "--af=volume=0.55",
                "--demuxer-lavf-format=mp3",
                "-",
            ])
            .stdin(Stdio::piped())
            .spawn()
        {
            if let Some(mut pipe) = player.stdin.take() {
                let _ = pipe.write_all(clip);
            }
            let _ = player.wait();
        }
    }
}
