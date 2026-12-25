//! The Slint window owns the OpenGL context. Keep all GL calls, including
//! player creation and destruction, inside its rendering notifier.
use super::{Command, Sender, Trial};
use glow::{HasContext, NativeFramebuffer, NativeTexture};
use lite_player::{EmbeddedPlayer, VideoDecoder};
use slint::{
    BorrowedOpenGLTextureBuilder, ComponentHandle, GraphicsAPI, Image, RenderingState, Timer,
    TimerMode,
};
use std::{
    cell::RefCell,
    ffi::{c_void, CStr},
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

type Resolver<'a> = &'a dyn Fn(&CStr) -> *const c_void;
type Observer = Rc<RefCell<Option<Box<dyn FnMut()>>>>;

struct Target {
    texture: NativeTexture,
    fbo: NativeFramebuffer,
    size: (u32, u32),
}

impl Target {
    unsafe fn new(gl: &glow::Context, size: (u32, u32)) -> Result<Self, String> {
        let texture = gl.create_texture()?;
        let fbo = match gl.create_framebuffer() {
            Ok(id) => id,
            Err(err) => {
                gl.delete_texture(texture);
                return Err(err);
            }
        };
        let target = Self { texture, fbo, size };
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        for (param, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, param, value as i32);
        }
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            size.0 as i32,
            size.1 as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
            target.free(gl);
            return Err("OpenGL video framebuffer incomplete".into());
        }
        Ok(target)
    }

    unsafe fn free(self, gl: &glow::Context) {
        gl.delete_framebuffer(self.fbo);
        gl.delete_texture(self.texture);
    }
}

// FemtoVG flushes its clear pass before BeforeRendering. mpv expects default
// clipping and blending, and Slint snapshots render to a nonzero framebuffer.
unsafe fn with_gl<T>(gl: &glow::Context, draw: impl FnOnce() -> T) -> T {
    let fbo = gl.get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING);
    let mut viewport = [0; 4];
    gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
    for state in [
        glow::BLEND,
        glow::CULL_FACE,
        glow::DEPTH_TEST,
        glow::SCISSOR_TEST,
        glow::STENCIL_TEST,
    ] {
        gl.disable(state);
    }
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, None);
    gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
    let result = draw();
    gl.bind_framebuffer(glow::FRAMEBUFFER, fbo);
    gl.viewport(viewport[0], viewport[1], viewport[2], viewport[3]);
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, None);
    gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
    result
}

fn wakeup(app: &Trial) -> Arc<dyn Fn() + Send + Sync> {
    let weak = app.as_weak();
    let queued = Arc::new(AtomicBool::new(false));
    Arc::new(move || {
        if !queued.swap(true, Ordering::AcqRel) {
            let ready = queued.clone();
            let _ = weak.upgrade_in_event_loop(move |app| {
                ready.store(false, Ordering::Release);
                app.window().request_redraw();
            });
        }
    })
}

struct Stream {
    id: u64,
    player: EmbeddedPlayer,
    target: Option<Target>,
    paused_seek: bool,
}

struct Request {
    id: u64,
    path: PathBuf,
    started: Instant,
}

struct State {
    request: Option<Request>,
    stream: Option<Stream>,
    gl: Option<glow::Context>,
    fallback: bool,
    decoder: VideoDecoder,
    reclaim: Timer,
    drains: u8,
}

impl Drop for State {
    fn drop(&mut self) {
        // A failed make-current during window destruction can bypass
        // RenderingTeardown. Do not call GL destructors on a lost context.
        if let Some(mut stream) = self.stream.take() {
            stream.player.set_mute(true);
            stream.player.stop();
            std::mem::forget(stream.player);
        }
    }
}

impl State {
    unsafe fn release(&mut self, app: Option<&Trial>) {
        if let Some(stream) = self.stream.take() {
            if let Some(app) = app {
                app.set_video_frame(Image::default());
                app.set_frame_number(0);
            }
            let gl = self.gl.as_ref().unwrap();
            with_gl(gl, || {
                drop(stream.player);
                if let Some(target) = stream.target {
                    target.free(gl);
                }
            });
        }
    }

    unsafe fn draw(&mut self, app: &Trial, api: &GraphicsAPI) -> Result<(), String> {
        let GraphicsAPI::NativeOpenGL { get_proc_address } = api else {
            return Err("Window has no OpenGL context".into());
        };
        let resolve: Resolver = *get_proc_address;
        let gl = self
            .gl
            .get_or_insert_with(|| glow::Context::from_loader_function_cstr(resolve));
        if gl.version().major < 3 {
            return Err("OpenGL 3 required for video".into());
        }
        let request = self.request.as_ref().unwrap();
        with_gl(gl, || {
            if self.stream.is_none() {
                let mut player =
                    EmbeddedPlayer::new_gl_with_decoder(resolve, wakeup(app), self.decoder)?;
                player.load_file(&request.path, !app.get_sound_on())?;
                let volume = app.global::<crate::VideoControls>().get_volume();
                if volume != 100 {
                    player.set_volume(volume);
                }
                if app.get_paused() {
                    player.set_pause(true);
                }
                self.stream = Some(Stream {
                    id: request.id,
                    player,
                    target: None,
                    paused_seek: false,
                });
            }
            let stream = self.stream.as_mut().unwrap();
            let first = app.get_frame_number() == 0;
            if app.get_paused() && !first && !stream.paused_seek {
                return Ok(());
            }
            let ready = stream.player.poll()?;
            app.set_has_sound(stream.player.audio_available());
            if app.get_current() >= 0 || app.get_archive_video() || app.get_pick_mode() > 0 {
                if let Some(duration) = stream.player.duration_ms() {
                    let ui = app.global::<crate::VideoControls>();
                    if ui.get_duration_ms() != duration {
                        ui.set_duration_ms(duration);
                    }
                }
            }
            let staged = first && stream.target.is_some();
            let confirmed = stream.player.display_size_known();
            if !ready && !(staged && confirmed) {
                return Ok(());
            }
            let size = stream.player.surface_size(1280);
            let resize = stream
                .target
                .as_ref()
                .is_none_or(|target| target.size != size);
            if resize {
                let target = Target::new(gl, size)?;
                if let Some(old) = stream.target.replace(target) {
                    app.set_video_frame(Image::default());
                    old.free(gl);
                }
            }
            let target = stream.target.as_ref().unwrap();
            let (w, h) = target.size;
            // Acknowledge the first frame immediately, even if mpv has not
            // reported the aspect yet. Keep that texture off screen until
            // confirmation, redrawing the cached frame only if it changed.
            if ready || resize {
                stream.player.render_gl(target.fbo.0.get(), w, h)?;
            }
            if first && !confirmed && !staged {
                return Ok(());
            }
            if first || resize {
                // mpv writes the source top row at v=0. The texture remains
                // owned by this stream until the Slint image has been cleared.
                app.set_video_frame(
                    BorrowedOpenGLTextureBuilder::new_gl_2d_rgba_texture(
                        target.texture.0,
                        (w, h).into(),
                    )
                    .build(),
                );
                if std::env::var_os("LAKOMICS_VIDEO_TRACE").is_some() {
                    eprintln!(
                        "OpenGL video {w}x{h}, texture ready {:?}, {:?} decoder {}, {}",
                        request.started.elapsed(),
                        self.decoder,
                        stream.player.current_hwdec().unwrap_or("pending"),
                        gl.get_parameter_string(glow::RENDERER)
                    );
                }
            }
            app.set_frame_number(app.get_frame_number().saturating_add(1));
            Ok(())
        })
    }

    /// The NVIDIA driver keeps deleted textures, in RAM as well as video memory,
    /// until the GPU queue is drained. Without this, every full-size picture
    /// viewed in a session stays allocated. Half a second after drawing begins,
    /// drain a few frames in a row: the driver lets go some frames late.
    unsafe fn after(&mut self, app: &Trial, api: &GraphicsAPI, owner: &Rc<RefCell<State>>) {
        let mut wait = 500;
        if self.drains > 0 {
            if let GraphicsAPI::NativeOpenGL { get_proc_address } = api {
                let resolve: Resolver = *get_proc_address;
                self.gl
                    .get_or_insert_with(|| glow::Context::from_loader_function_cstr(resolve))
                    .finish();
            }
            self.drains -= 1;
            if self.drains == 0 {
                return;
            }
            wait = 30;
        }
        if self.reclaim.running() {
            return;
        }
        let (owner, app) = (Rc::downgrade(owner), app.as_weak());
        self.reclaim.start(
            TimerMode::SingleShot,
            Duration::from_millis(wait),
            move || {
                if let (Some(owner), Some(app)) = (owner.upgrade(), app.upgrade()) {
                    let mut state = owner.borrow_mut();
                    if state.drains == 0 {
                        state.drains = 3;
                    }
                    app.window().request_redraw();
                }
            },
        );
    }

    unsafe fn before(&mut self, app: &Trial, api: &GraphicsAPI, sender: &Sender) {
        if app.get_private_mode() {
            self.request = None;
        }
        if self.stream.as_ref().map(|s| s.id) != self.request.as_ref().map(|r| r.id) {
            self.release(Some(app));
        }
        if self.request.is_none() {
            return;
        }
        if let Err(err) = self.draw(app, api) {
            eprintln!("Using software video output: {err}");
            self.release(Some(app));
            self.fallback = true;
            let req = self.request.take().unwrap();
            sender.send(Command::Open(
                req.id,
                req.path,
                app.global::<crate::VideoControls>().get_volume(),
            ));
            sender.send(Command::Controls {
                paused: app.get_paused(),
                muted: !app.get_sound_on(),
            });
        }
    }
}

#[derive(Clone)]
pub(super) struct Output {
    state: Rc<RefCell<State>>,
    software_only: bool,
    observer: Observer,
    sender: Sender,
}

impl Output {
    pub(super) fn attach(app: &Trial, sender: Sender, decoder: VideoDecoder) -> Self {
        let mut output = Self {
            software_only: false,
            state: Rc::new(RefCell::new(State {
                decoder,
                request: None,
                stream: None,
                gl: None,
                fallback: false,
                reclaim: Timer::default(),
                drains: 0,
            })),
            observer: Rc::default(),
            sender,
        };
        let handle = output.clone();
        let weak = app.as_weak();
        let installed = app.window().set_rendering_notifier(move |event, api| {
            let app = weak.upgrade();
            // Slint makes this window's context current for both callbacks.
            match event {
                RenderingState::BeforeRendering => {
                    if let Some(app) = app {
                        unsafe { handle.state.borrow_mut().before(&app, api, &handle.sender) };
                    }
                }
                RenderingState::RenderingTeardown => {
                    let mut state = handle.state.borrow_mut();
                    unsafe { state.release(app.as_ref()) };
                    state.gl = None;
                }
                RenderingState::AfterRendering => {
                    if let Some(app) = &app {
                        unsafe { handle.state.borrow_mut().after(app, api, &handle.state) };
                    }
                    if let Some(observer) = handle.observer.borrow_mut().as_mut() {
                        observer();
                    }
                }
                _ => {}
            }
        });
        output.software_only =
            installed.is_err() || std::env::var_os("LAKOMICS_VIDEO_SOFTWARE").is_some();
        output
    }

    pub(super) fn after_render(&self, observer: impl FnMut() + 'static) {
        *self.observer.borrow_mut() = Some(Box::new(observer));
    }

    pub(super) fn playback_ms(&self, software_ms: i32) -> i32 {
        let state = self.state.borrow();
        if self.software_only || state.fallback {
            return software_ms;
        }
        state
            .stream
            .as_ref()
            .filter(|stream| state.request.as_ref().is_some_and(|r| r.id == stream.id))
            .and_then(|stream| stream.player.position_ms())
            .unwrap_or(-1)
    }

    pub(super) fn volume(&self, volume: i32) {
        let state = self.state.borrow();
        if self.software_only || state.fallback {
            self.sender.send(Command::Volume(volume));
        } else if let Some(stream) = &state.stream {
            if state.request.as_ref().is_some_and(|r| r.id == stream.id) {
                stream.player.set_volume(volume);
            }
        }
    }

    pub(super) fn seek(&self, position: i32, paused: bool) {
        let mut state = self.state.borrow_mut();
        if self.software_only || state.fallback {
            self.sender.send(Command::Seek(position, paused));
            return;
        }
        let Some(id) = state.request.as_ref().map(|r| r.id) else {
            return;
        };
        if let Some(stream) = state.stream.as_mut().filter(|s| s.id == id) {
            // mpv can emit a redraw for the old frame before the actual seek
            // finishes. Keep servicing render notifications until resume.
            stream.paused_seek = paused;
            stream.player.seek_ms(position);
        }
    }

    pub(super) fn controls(&self, paused: bool, muted: bool) {
        let mut state = self.state.borrow_mut();
        if self.software_only || state.fallback {
            self.sender.send(Command::Controls { paused, muted });
            return;
        }
        let Some(id) = state.request.as_ref().map(|r| r.id) else {
            return;
        };
        if let Some(stream) = state.stream.as_mut().filter(|s| s.id == id) {
            if !paused {
                stream.paused_seek = false;
            }
            stream.player.set_mute(muted);
            stream.player.set_pause(paused);
        }
    }

    pub(super) fn select(&self, app: &Trial, id: u64, path: Option<PathBuf>) {
        let mut state = self.state.borrow_mut();
        if self.software_only {
            self.sender.send(path.map_or(Command::Close, |path| {
                Command::Open(id, path, app.global::<crate::VideoControls>().get_volume())
            }));
            return;
        }
        // A bad file must not disable GPU output for subsequent previews.
        if std::mem::take(&mut state.fallback) {
            self.sender.send(Command::Close);
        }
        if let Some(stream) = &mut state.stream {
            // A hidden window may not redraw until restored. Silence it now.
            stream.player.set_mute(true);
            stream.player.stop();
        }
        state.request = path.map(|path| Request {
            id,
            path,
            started: Instant::now(),
        });
        app.window().request_redraw();
    }
}
