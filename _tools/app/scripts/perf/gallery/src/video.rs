//! Local clip playback for the Windows gallery trial. Sound is opt-in.
use super::{audio, Trial};
use slint::{ComponentHandle, Image, Rgb8Pixel, SharedPixelBuffer, Timer, TimerMode};
use std::{
    cell::RefCell,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::mpsc::{self, SyncSender},
    thread::{self, JoinHandle},
    time::Duration,
};

type Frame = SharedPixelBuffer<Rgb8Pixel>;
const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;

enum Request {
    Start(SyncSender<Frame>),
    Stop,
    Exit,
}

fn decoder(clip: &Path, frames: SyncSender<Frame>) -> std::io::Result<(Child, JoinHandle<()>)> {
    let mut cmd = Command::new("ffmpeg");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = cmd
        .args([
            "-nostdin",
            "-loglevel",
            "error",
            "-stream_loop",
            "-1",
            "-threads",
            "2",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(clip)
        .args([
            "-an",
            "-vf",
            &format!("scale={WIDTH}:{HEIGHT},fps=24"),
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut stdout = child.stdout.take().unwrap();
    let reader = thread::spawn(move || loop {
        let mut frame = Frame::new(WIDTH, HEIGHT);
        if stdout.read_exact(frame.make_mut_bytes()).is_err() || frames.send(frame).is_err() {
            break;
        }
    });
    Ok((child, reader))
}

// Only this thread launches or waits on FFmpeg. The UI drops the frame receiver
// before sending a stop request, releasing a reader blocked during pause.
fn supervise(clip: PathBuf, requests: mpsc::Receiver<Request>) {
    let mut running = None::<(Child, JoinHandle<()>)>;
    loop {
        let request = requests.recv();
        if let Some((mut child, reader)) = running.take() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
        }
        match request {
            Ok(Request::Start(frames)) => running = decoder(&clip, frames).ok(),
            Ok(Request::Stop) => {}
            Ok(Request::Exit) | Err(_) => break,
        }
    }
}

pub struct Playback {
    timer: Rc<RefCell<Option<Timer>>>,
    requests: mpsc::Sender<Request>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.timer.borrow_mut().take();
        let _ = self.requests.send(Request::Exit);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub fn attach(app: &Trial, clip: PathBuf) -> Playback {
    let sound = Rc::new(RefCell::new(audio::Playback::new(clip.clone())));
    let weak = app.as_weak();
    app.on_sync_audio(move || {
        let app = weak.unwrap();
        let mut playback = sound.borrow_mut();
        playback.update(
            app.get_frame_number(),
            app.get_paused(),
            app.get_sound_on() && !app.get_hidden_item() && !app.get_video_error(),
        );
        app.set_audio_error(playback.failed());
    });
    let (requests, rx) = mpsc::channel();
    let playback = Playback {
        timer: Rc::new(RefCell::new(None)),
        requests: requests.clone(),
        worker: Some(thread::spawn(move || supervise(clip, rx))),
    };
    let active = Rc::downgrade(&playback.timer);
    let weak = app.as_weak();
    app.on_play_video(move |play| {
        let Some(active) = active.upgrade() else {
            return;
        };
        let app = weak.unwrap();
        active.borrow_mut().take();
        app.set_frame_number(0);
        app.set_video_frame(Image::default());
        app.set_sound_on(false);
        app.invoke_sync_audio();
        app.set_paused(false);
        app.set_video_error(false);
        if !play {
            let _ = requests.send(Request::Stop);
            return;
        }
        // A single queued frame keeps pause bounded. A fresh channel for each
        // opening also prevents frames from a previous session leaking through.
        let (frames, rx) = mpsc::sync_channel(1);
        if requests.send(Request::Start(frames)).is_err() {
            app.set_video_error(true);
            return;
        }
        let timer = Timer::default();
        let weak = app.as_weak();
        timer.start(
            TimerMode::Repeated,
            Duration::from_micros(41_667),
            move || {
                let app = weak.unwrap();
                if app.window().is_minimized()
                    || !i_slint_core::window::WindowInner::from_pub(app.window()).active()
                {
                    app.set_paused(true);
                }
                if app.get_paused() || app.get_video_error() {
                    return;
                }
                match rx.try_recv() {
                    Ok(frame) => {
                        app.set_video_frame(Image::from_rgb8(frame));
                        app.set_frame_number(app.get_frame_number() + 1);
                    }
                    Err(mpsc::TryRecvError::Disconnected) => app.set_video_error(true),
                    Err(mpsc::TryRecvError::Empty) => {}
                }
                app.invoke_sync_audio();
            },
        );
        active.replace(Some(timer));
    });
    playback
}
