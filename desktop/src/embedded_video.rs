//! Windows viewer and temporary file preview share Lite Play's in-process engine.
//! The software fallback transfers at most one pending frame to Slint.
#[path = "gl_video.rs"]
mod gl_video;
use super::Trial;
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode};
use std::{
    cell::Cell,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc,
    },
    thread,
    time::Duration,
};

enum Command {
    Open(u64, PathBuf, i32),
    Seek(i32, bool),
    Volume(i32),
    Controls { paused: bool, muted: bool },
    Close,
    ReleaseIdle(u64),
    Exit,
}

#[derive(Clone)]
struct Sender {
    tx: mpsc::Sender<Command>,
    thread: thread::Thread,
    generation: Arc<AtomicU64>,
}

impl Sender {
    fn send(&self, command: Command) {
        if self.tx.send(command).is_ok() {
            self.thread.unpark();
        }
    }
}

pub struct Playback {
    output: gl_video::Output,
    sender: Sender,
    worker: Option<thread::JoinHandle<()>>,
    focus: Rc<Timer>,
}
impl Playback {
    pub fn after_render(&self, observer: impl FnMut() + 'static) {
        self.output.after_render(observer);
    }
}
impl Drop for Playback {
    fn drop(&mut self) {
        self.focus.stop();
        self.sender.send(Command::Exit);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

// Return unused low-fragmentation heap pages after the user leaves playback.
// Do this on the existing worker, away from the GL thread.
fn trim_idle_heaps() {
    #[repr(C)]
    struct Optimize {
        version: u32,
        flags: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn HeapSetInformation(
            heap: *mut std::ffi::c_void,
            kind: i32,
            data: *const Optimize,
            len: usize,
        ) -> i32;
    }
    const HEAP_OPTIMIZE_RESOURCES: i32 = 3;
    let options = Optimize {
        version: 1,
        flags: 0,
    };
    // A null heap asks Windows to decommit unused segments in this process.
    unsafe {
        HeapSetInformation(
            std::ptr::null_mut(),
            HEAP_OPTIMIZE_RESOURCES,
            &options,
            std::mem::size_of_val(&options),
        );
    }
}

fn worker(rx: mpsc::Receiver<Command>, window: slint::Weak<Trial>, generation: Arc<AtomicU64>) {
    use lite_player::EmbeddedPlayer;
    let mut surface = None;
    let mut player: Option<EmbeddedPlayer> = None;
    let mut paused = false;
    let mut paused_seek = false;
    let mut playing = None;
    let queued = Arc::new(AtomicBool::new(false));
    loop {
        let message = if playing.is_none() || (paused && !paused_seek && surface.is_some()) {
            Some(rx.recv().unwrap_or(Command::Exit))
        } else {
            rx.try_recv().ok()
        };
        if matches!(message, Some(Command::Exit)) {
            break;
        }
        let result = (|| -> Result<(), String> {
            match message {
                Some(Command::Open(id, path, volume)) => {
                    if generation.load(Ordering::Acquire) != id {
                        return Ok(());
                    }
                    playing = Some(id);
                    surface = None;
                    paused = false;
                    if player.is_none() {
                        player = Some(EmbeddedPlayer::new()?);
                    }
                    paused_seek = false;
                    let engine = player.as_mut().unwrap();
                    engine.load_file(&path, true)?;
                    engine.set_volume(volume);
                    engine.set_pause(false);
                }
                Some(Command::Volume(volume)) => {
                    if let Some(engine) = &player {
                        engine.set_volume(volume);
                    }
                }
                Some(Command::Seek(position, while_paused)) => {
                    if let Some(engine) = &player {
                        paused_seek = while_paused;
                        engine.seek_ms(position);
                    }
                }
                Some(Command::Controls {
                    paused: stop,
                    muted,
                }) => {
                    if let Some(engine) = &mut player {
                        engine.set_mute(muted);
                        engine.set_pause(stop);
                        paused = stop;
                        if !stop {
                            paused_seek = false;
                        }
                    }
                }
                Some(Command::Close) => {
                    playing = None;
                    if let Some(mut engine) = player.take() {
                        engine.stop();
                    }
                }
                Some(Command::ReleaseIdle(id)) => {
                    if generation.load(Ordering::Acquire) == id && playing.is_none() {
                        trim_idle_heaps();
                    }
                }
                Some(Command::Exit) => unreachable!(),
                None => {
                    let id = playing.unwrap();
                    let engine = player.as_mut().unwrap();
                    if queued.load(Ordering::Acquire) {
                        engine.wait(Duration::from_millis(12));
                        return Ok(());
                    }
                    let previous = engine.position_ms();
                    let ready = engine.poll()?;
                    if !ready {
                        // The time-pos event can follow the final paused frame.
                        // A sleeping decoder wakes for either commands or mpv.
                        if paused_seek {
                            if let Some(ms) =
                                engine.position_ms().filter(|ms| Some(*ms) != previous)
                            {
                                let serial = generation.clone();
                                let _ = window.upgrade_in_event_loop(move |app| {
                                    if serial.load(Ordering::Acquire) == id
                                        && !app.get_private_mode()
                                    {
                                        app.global::<crate::ViewerActions>().set_software_ms(ms);
                                    }
                                });
                            }
                            thread::park();
                        } else {
                            engine.wait(Duration::from_millis(12));
                        }
                        return Ok(());
                    }
                    let allow_paused = paused_seek || surface.is_none();
                    let duration = engine.duration_ms().unwrap_or(0);
                    let (width, height) = *surface.get_or_insert_with(|| engine.surface_size(1280));
                    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(width, height);
                    engine.render(width, height, width as usize * 4, pixels.make_mut_bytes())?;
                    let audio = engine.audio_available();
                    let position = engine.position_ms().unwrap_or(-1);
                    let pending = queued.clone();
                    pending.store(true, Ordering::Release);
                    let serial = generation.clone();
                    let wake = thread::current();
                    window
                        .upgrade_in_event_loop(move |app| {
                            pending.store(false, Ordering::Release);
                            wake.unpark();
                            if serial.load(Ordering::Acquire) != id
                                || app.get_private_mode()
                                || (app.get_paused() && !allow_paused)
                            {
                                return;
                            }
                            app.global::<crate::ViewerActions>()
                                .set_software_ms(position);
                            let ui = app.global::<crate::VideoControls>();
                            if (app.get_current() >= 0
                                || app.get_archive_video()
                                || app.get_pick_mode() > 0)
                                && duration > 0
                                && ui.get_duration_ms() != duration
                            {
                                ui.set_duration_ms(duration);
                            }
                            app.set_has_sound(audio);
                            app.set_video_frame(Image::from_rgba8(pixels));
                            app.set_frame_number(app.get_frame_number().saturating_add(1));
                        })
                        .map_err(|_| "Viewer closed".to_owned())?;
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            player = None;
            if let Some(id) = playing.take() {
                eprintln!("Video playback failed: {error}");
                let serial = generation.clone();
                let _ = window.upgrade_in_event_loop(move |app| {
                    if serial.load(Ordering::Acquire) == id {
                        app.set_video_error(true);
                        app.set_video_frame(Image::default());
                        app.set_sound_on(false);
                    }
                });
            }
        }
    }
}

// Pointing at a gallery tile plays a silent preview.
fn hover_preview(app: &Trial) -> bool {
    app.get_hover_video() >= 0 && app.get_current() < 0
}

pub fn attach(
    app: &Trial,
    fixture: Option<PathBuf>,
    decoder: lite_player::VideoDecoder,
) -> Playback {
    let (tx, rx) = mpsc::channel();
    let generation = Arc::new(AtomicU64::new(0));
    let serial = generation.clone();
    let window = app.as_weak();
    let worker = thread::spawn(move || worker(rx, window, serial));
    let sender = Sender {
        tx,
        thread: worker.thread().clone(),
        generation,
    };
    let focus = Rc::new(Timer::default());
    let active = Rc::new(Cell::new(false));
    let weak = app.as_weak();
    let output = gl_video::Output::attach(app, sender.clone(), decoder);
    let clock = output.clone();
    app.global::<crate::ViewerActions>()
        .on_playback_ms(move |fallback| clock.playback_ms(fallback));
    let ui = app.global::<crate::VideoControls>();
    let seek = output.clone();
    let owner = app.as_weak();
    let enabled = active.clone();
    ui.on_seek(move |position| {
        let app = owner.unwrap();
        let ui = app.global::<crate::VideoControls>();
        if !enabled.get()
            || (app.get_current() < 0 && !app.get_archive_video() && app.get_pick_mode() <= 0)
            || app.get_private_mode()
            || app.get_video_error()
            || ui.get_duration_ms() <= 0
        {
            return;
        }
        seek.seek(position, app.get_paused());
    });
    let audio = output.clone();
    let owner = app.as_weak();
    ui.on_set_volume(move |volume| {
        let app = owner.unwrap();
        let volume = volume.clamp(0, 100);
        app.global::<crate::VideoControls>().set_volume(volume);
        audio.volume(volume);
    });
    let sync = output.clone();
    let opened = active.clone();
    // Viewers start with sound. A mute chosen by the user carries over to the next video.
    let silenced = Rc::new(Cell::new(false));
    let choice = silenced.clone();
    app.on_sync_audio(move || {
        let app = weak.unwrap();
        if opened.get() {
            if !hover_preview(&app) && !app.get_private_mode() && !app.get_video_error() {
                choice.set(!app.get_sound_on());
            }
            sync.controls(
                app.get_paused(),
                !app.get_sound_on() || app.get_private_mode(),
            );
        }
    });
    let weak = app.as_weak();
    let control = sender.clone();
    let route = output.clone();
    let timer = focus.clone();
    app.set_can_play_drop(true);
    let sample_sound = app.get_has_sound();
    let open = move |path: Option<PathBuf>| {
        let app = weak.unwrap();
        let id = control.generation.fetch_add(1, Ordering::AcqRel) + 1;
        active.set(false);
        timer.stop();
        app.global::<crate::ViewerActions>().set_software_ms(-1);
        let ui = app.global::<crate::VideoControls>();
        ui.set_position_ms(0);
        ui.set_duration_ms(0);
        app.set_frame_number(0);
        app.set_video_frame(Image::default());
        let sound = path.is_some() && !silenced.get() && !hover_preview(&app);
        app.set_sound_on(sound);
        app.set_has_sound(sample_sound && path.is_none());
        app.set_paused(false);
        app.set_video_error(false);
        app.set_audio_error(false);
        if let Some(path) = path.filter(|_| !app.get_private_mode()) {
            active.set(true);
            route.select(&app, id, Some(path));
            route.controls(false, !sound);
            let weak = app.as_weak();
            let clock = route.clone();
            let mut tick = 0;
            timer.start(TimerMode::Repeated, Duration::from_millis(40), move || {
                let Some(app) = weak.upgrade() else { return };
                if (app.get_current() >= 0 || app.get_archive_video() || app.get_pick_mode() > 0)
                    && !app.get_private_mode()
                    && !app.get_video_error()
                {
                    if tick == 0 || app.get_paused() {
                        let ui = app.global::<crate::VideoControls>();
                        let position = clock
                            .playback_ms(app.global::<crate::ViewerActions>().get_software_ms());
                        if position >= 0 && ui.get_position_ms() != position {
                            ui.set_position_ms(position);
                        }
                    }
                    tick = (tick + 1) % 5;
                }
                if app.window().is_minimized()
                    || !i_slint_core::window::WindowInner::from_pub(app.window()).active()
                {
                    app.set_paused(true);
                }
            });
        } else {
            route.select(&app, id, None);
            let sender = control.clone();
            Timer::single_shot(Duration::from_millis(300), move || {
                sender.send(Command::ReleaseIdle(id))
            });
        }
    };
    let preview = open.clone();
    app.on_play_drop_video(move |path| {
        preview((!path.is_empty()).then(|| PathBuf::from(path.as_str())))
    });
    app.on_play_video(move |play| open(if play { fixture.clone() } else { None }));
    Playback {
        output,
        sender,
        worker: Some(worker),
        focus,
    }
}
