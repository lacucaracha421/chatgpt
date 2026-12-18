//! A windowless player for the gallery. The HWND player keeps its
//! own device, options and loader; both use the same mpv command/event bindings.
#[path = "embedded_gl.rs"]
mod gl;
pub use gl::VideoDecoder;

use super::{load_sym, MpvApi, MpvHandle, MpvPlayer, MpvUpdate};
use std::ffi::{c_int, c_void, CStr, CString};
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, Prefix};
use std::ptr::null_mut;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::LibraryLoader::{
    LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

// mpv/render.h. Resolve these only for the embedded player.
#[repr(C)]
struct Param {
    kind: c_int,
    data: *mut c_void,
}

impl Param {
    const END: Self = Self {
        kind: 0,
        data: null_mut(),
    };
    fn value<T>(kind: c_int, data: &mut T) -> Self {
        Self {
            kind,
            data: std::ptr::from_mut(data).cast(),
        }
    }
}

#[repr(C)]
#[derive(Default)]
struct FrameInfo {
    flags: u64,
    target_time: i64,
}

const API_TYPE: c_int = 1;
const NEXT_FRAME_INFO: c_int = 11;
const SW_SIZE: c_int = 17;
const SW_FORMAT: c_int = 18;
const SW_STRIDE: c_int = 19;
const SW_POINTER: c_int = 20;
const UPDATE_FRAME: u64 = 1;
const FRAME_PRESENT: u64 = 1;

type Context = *mut c_void;
type Callback = unsafe extern "C" fn(*mut c_void);

struct RenderApi {
    create: unsafe extern "C" fn(*mut Context, *mut MpvHandle, *mut Param) -> c_int,
    set_update: unsafe extern "C" fn(Context, Option<Callback>, *mut c_void),
    update: unsafe extern "C" fn(Context) -> u64,
    get_info: unsafe extern "C" fn(Context, Param) -> c_int,
    render: unsafe extern "C" fn(Context, *mut Param) -> c_int,
    free: unsafe extern "C" fn(Context),
}

impl RenderApi {
    fn bind(module: HMODULE) -> Result<Self, String> {
        unsafe {
            Ok(Self {
                create: load_sym(module, b"mpv_render_context_create\0")?,
                set_update: load_sym(module, b"mpv_render_context_set_update_callback\0")?,
                update: load_sym(module, b"mpv_render_context_update\0")?,
                get_info: load_sym(module, b"mpv_render_context_get_info\0")?,
                render: load_sym(module, b"mpv_render_context_render\0")?,
                free: load_sym(module, b"mpv_render_context_free\0")?,
            })
        }
    }
}

fn bundled_api() -> Result<MpvApi, String> {
    let dll = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("libmpv-2.dll");
    let wide: Vec<_> = dll.as_os_str().encode_wide().chain([0]).collect();
    // Never resolve the DLL or its dependencies relative to a media directory.
    let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
    let module = unsafe { LoadLibraryExW(PCWSTR(wide.as_ptr()), None, flags) }
        .map_err(|err| format!("libmpv-2.dll 로드 실패 ({err})"))?;
    MpvApi::bind(module)
}

/// A separate audio-only handle for short, bundled effects. Run it on a
/// worker so audio device initialization never blocks a UI or video frame.
pub struct SoundPlayer(MpvPlayer);

impl SoundPlayer {
    pub fn new() -> Result<Self, String> {
        let api = bundled_api()?;
        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err("Could not create audio player".into());
        }
        let init = || -> Result<(), String> {
            for (name, value) in [
                (c"config", c"no"),
                (c"load-scripts", c"no"),
                (c"ytdl", c"no"),
                (c"autoload-files", c"no"),
                (c"access-references", c"no"),
                (c"video", c"no"),
                (c"audio-display", c"no"),
                (c"sid", c"no"),
                (c"demuxer", c"lavf"),
                (c"demuxer-lavf-format", c"mp3"),
                (c"demuxer-lavf-o", c"protocol_whitelist=none"),
                (c"audio-buffer", c"0.05"),
                (c"af", c"volume=0.55"),
            ] {
                if unsafe { (api.set_option_string)(handle, name.as_ptr(), value.as_ptr()) } < 0 {
                    return Err(format!("Unsupported sound option {name:?}"));
                }
            }
            if unsafe { (api.initialize)(handle) } < 0 {
                return Err("Could not initialize audio".into());
            }
            Ok(())
        };
        if let Err(err) = init() {
            unsafe { (api.terminate_destroy)(handle) };
            return Err(err);
        }
        Ok(Self(MpvPlayer {
            api,
            handle,
            active_vo: String::new(),
        }))
    }

    /// Only accepts the application's embedded audio, never a path or URL.
    pub fn play(&self, clip: &'static [u8]) -> bool {
        use std::fmt::Write;
        let mut stream = String::with_capacity(6 + clip.len() * 2);
        stream.push_str("hex://");
        for byte in clip {
            let _ = write!(stream, "{byte:02x}");
        }
        self.0.drain_events();
        self.0.command(&["loadfile", &stream, "replace"])
    }
}

fn local(path: &Path) -> bool {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return false;
    };
    let drive = [u16::from(letter), b':' as u16, b'\\' as u16, 0];
    // Removable, fixed and RAM disks. Exclude network mappings and UNC paths.
    path.is_absolute() && matches!(unsafe { GetDriveTypeW(PCWSTR(drive.as_ptr())) }, 2 | 3 | 6)
}

fn initialize(
    api: &MpvApi,
    handle: *mut MpvHandle,
    gl_decoder: Option<VideoDecoder>,
) -> Result<(), String> {
    // The only input is mpv's own file stream. Force a specific libavformat
    // demuxer on load, deny nested protocols and disable mpv's auxiliary reads.
    let common = [
        ("config", "no"),
        ("load-scripts", "no"),
        ("ytdl", "no"),
        ("autoload-files", "no"),
        ("access-references", "no"),
        ("ordered-chapters", "no"),
        ("demuxer", "lavf"),
        ("demuxer-lavf-o", "protocol_whitelist=none"),
        ("sid", "no"),
        ("osc", "no"),
        ("osd-level", "0"),
        ("input-default-bindings", "no"),
        ("vo", "libmpv"),
        ("keepaspect", "yes"),
        ("vd-lavc-threads", "2"),
        ("loop-file", "inf"),
        ("mute", "yes"),
    ];
    // The gallery has a small, bounded preview surface. Avoid holding the
    // full-resolution intermediate textures used by multi-pass scaling.
    let output = gl_decoder.map(|_| {
        [
            ("video-timing-offset", "0"),
            ("scale", "bilinear"),
            ("cscale", "bilinear"),
            ("dscale", "bilinear"),
            ("dither", "ordered"),
            ("interpolation", "no"),
            ("correct-downscaling", "no"),
        ]
    });
    for (key, value) in common
        .into_iter()
        .chain(gl_decoder.unwrap_or(VideoDecoder::Software).options())
        .chain(output.into_iter().flatten())
    {
        let name = CString::new(key).unwrap();
        let value = CString::new(value).unwrap();
        let result = unsafe { (api.set_option_string)(handle, name.as_ptr(), value.as_ptr()) };
        if result < 0 {
            return Err(format!("mpv 옵션 설정 실패 ({key}, {result})"));
        }
    }
    let result = unsafe { (api.initialize)(handle) };
    if result < 0 {
        return Err(format!("mpv 초기화 실패 ({result})"));
    }
    Ok(())
}

struct Signal(Arc<dyn Fn() + Send + Sync>);

unsafe extern "C" fn wake(signal: *mut c_void) {
    // Both mpv callbacks may race teardown. The allocation outlives the handle.
    let notify = &(*signal.cast::<Signal>()).0;
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| notify()));
}

/// Create and use on one thread. Raw mpv handles are not Send.
pub struct EmbeddedPlayer {
    player: MpvPlayer,
    api: RenderApi,
    ctx: Context,
    loaded: bool,
    audio: bool,
    position_ms: Option<i32>,
    duration_ms: Option<i32>,
    gl: Option<gl::State>,
    _signal: Arc<Signal>,
}

impl EmbeddedPlayer {
    pub fn new() -> Result<Self, String> {
        let worker = thread::current();
        Self::create(None, Arc::new(move || worker.unpark()))
    }

    /// Open a single-file player using the host's current OpenGL context.
    /// The wake callback can run on any thread. Post a redraw without waiting
    /// on the host or calling mpv from the callback.
    ///
    /// # Safety
    /// Resolve the named GL functions correctly for this context, returning
    /// null for unsupported functions. Keep that same context current with
    /// default GL state during creation, poll, render_gl and destruction.
    pub unsafe fn new_gl(
        resolver: &dyn Fn(&CStr) -> *const c_void,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, String> {
        Self::new_gl_with_decoder(resolver, wake, VideoDecoder::Software)
    }

    /// Request a decoder for this GL player. mpv can fall back to CPU
    /// decoding for unsupported devices or media. Check `current_hwdec`
    /// after polling for the actual decoder.
    ///
    /// # Safety
    /// The same context and callback requirements as `new_gl` apply.
    pub unsafe fn new_gl_with_decoder(
        resolver: &dyn Fn(&CStr) -> *const c_void,
        wake: Arc<dyn Fn() + Send + Sync>,
        decoder: VideoDecoder,
    ) -> Result<Self, String> {
        Self::create(Some((gl::Init::new(&resolver), decoder)), wake)
    }

    fn create(
        init: Option<(gl::Init, VideoDecoder)>,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, String> {
        let api = bundled_api()?;
        let render = RenderApi::bind(api.module.0)?;
        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err("mpv 생성 실패".into());
        }
        let (mut init, decoder) = init.unzip();
        if let Err(error) = initialize(&api, handle, decoder) {
            unsafe { (api.terminate_destroy)(handle) };
            return Err(error);
        }
        let player = MpvPlayer {
            api,
            handle,
            active_vo: "libmpv".into(),
        };
        // Keep the GL thread free of synchronous property reads, even while paused.
        player.observe(super::PROP_TIME_POS, "time-pos", super::MPV_FORMAT_DOUBLE);
        player.observe(super::PROP_DURATION, "duration", super::MPV_FORMAT_DOUBLE);
        let mut ctx = null_mut();
        let gl = init.as_ref().map(|_| gl::State::new(&player)).transpose()?;
        let kind = if gl.is_some() { c"opengl" } else { c"sw" };
        let mut params = [
            Param {
                kind: API_TYPE,
                data: kind.as_ptr().cast_mut().cast(),
            },
            init.as_mut().map_or(Param::END, |init| {
                Param::value(gl::OPENGL_INIT_PARAMS, init)
            }),
            Param::END,
        ];
        let result = unsafe { (render.create)(&mut ctx, handle, params.as_mut_ptr()) };
        if result < 0 || ctx.is_null() {
            return Err(format!("mpv 화면 초기화 실패 ({result})"));
        }
        let signal = Arc::new(Signal(notify));
        let ptr = Arc::as_ptr(&signal).cast_mut().cast();
        unsafe {
            (player.api.set_wakeup_callback)(handle, Some(wake), ptr);
            (render.set_update)(ctx, Some(wake), ptr);
        }
        Ok(Self {
            player,
            api: render,
            ctx,
            loaded: false,
            audio: false,
            position_ms: None,
            duration_ms: None,
            gl,
            _signal: signal,
        })
    }

    pub fn load_file(&mut self, path: &Path, muted: bool) -> Result<(), String> {
        if self.gl.is_none() {
            self.stop();
        }
        const INVALID: &str = "로컬 MP4, MOV, WebM, MKV 동영상만 재생할 수 있어요.";
        if !local(path) {
            return Err(INVALID.into());
        }
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        if !local(&path) || !path.is_file() || path.to_str().is_none() {
            return Err(INVALID.into());
        }
        let ext = path.extension().and_then(|s| s.to_str()).ok_or(INVALID)?;
        let format = match ext.to_ascii_lowercase().as_str() {
            "mp4" | "mov" => "mov",
            "webm" | "mkv" => "matroska",
            _ => return Err(INVALID.into()),
        };
        // Never let a renamed playlist trigger auto-probing for another format.
        if let Some(gl) = &mut self.gl {
            return gl.load(&self.player, path.to_str().ok_or(INVALID)?, format, muted);
        }
        if !self.player.set_prop_str("demuxer-lavf-format", format) {
            return Err(INVALID.into());
        }
        self.player.set_mute(muted);
        if !self.player.load_file(&path) {
            return Err("동영상을 열 수 없어요.".into());
        }
        Ok(())
    }

    pub fn set_pause(&self, paused: bool) {
        if let Some(gl) = &self.gl {
            gl.control(&self.player, "pause", paused);
        } else {
            self.player.set_pause(paused);
        }
    }

    pub fn set_mute(&self, muted: bool) {
        if let Some(gl) = &self.gl {
            gl.control(&self.player, "mute", muted);
        } else {
            self.player.set_mute(muted);
        }
    }

    /// Seek within this clip. The GL thread only submits commands, never waits
    /// for the decoder to acknowledge a frame.
    pub fn seek_ms(&self, position: i32) {
        let Some(duration) = self.duration_ms else {
            return;
        };
        // Seeking to EOF would immediately loop to the start.
        let seconds = position.clamp(0, duration.saturating_sub(1)) as f64 / 1000.;
        let seconds = format!("{seconds:.3}");
        let args = ["seek", seconds.as_str(), "absolute+exact"];
        if let Some(gl) = &self.gl {
            gl.command(&self.player, &args);
        } else {
            self.player.command(&args);
        }
    }

    pub fn set_volume(&self, volume: i32) {
        let percent = volume.clamp(0, 100);
        if let Some(gl) = &self.gl {
            gl.command(&self.player, &["set", "volume", &percent.to_string()]);
        } else {
            self.player.set_volume(f64::from(percent));
        }
    }

    pub fn stop(&mut self) {
        if let Some(gl) = &mut self.gl {
            gl.stop(&self.player);
        } else {
            self.player.command(&["stop"]);
            self.player.drain_events();
        }
        self.loaded = false;
        self.position_ms = None;
        self.duration_ms = None;
        self.audio = false;
    }

    /// Match the source aspect without baking horizontal bars into a portrait frame.
    pub fn surface_size(&self, longest: u32) -> (u32, u32) {
        let dim = |key| {
            self.player
                .get_prop_string(key)?
                .parse::<u32>()
                .ok()
                .filter(|&x| x > 0)
        };
        let dims = self
            .gl
            .as_ref()
            .map_or_else(|| (dim("dwidth"), dim("dheight")), gl::State::dimensions);
        let (Some(w), Some(h)) = dims else {
            return (1280, 720);
        };
        let scale = |x: u32| ((x as f64 * longest as f64 / w.max(h) as f64).round() as u32).max(1);
        (scale(w), scale(h))
    }

    /// Latest observed media time, including pauses and loop restarts.
    pub fn position_ms(&self) -> Option<i32> {
        self.position_ms
    }

    pub fn duration_ms(&self) -> Option<i32> {
        self.duration_ms
    }

    pub fn audio_available(&self) -> bool {
        self.audio
    }

    /// Sleep until mpv signals an event/frame or the host unparks this thread.
    pub fn wait(&self, timeout: Duration) {
        thread::park_timeout(timeout);
    }

    /// Only report a queued frame, ignoring the initial renderer wakeup.
    pub fn poll(&mut self) -> Result<bool, String> {
        let events = if let Some(gl) = &mut self.gl {
            let events = self.player.drain_events_with(|event| gl.visit(event));
            gl.check()?;
            self.audio = gl.audio;
            events
        } else {
            self.player.drain_events()
        };
        for event in events {
            match event {
                MpvUpdate::PlaybackError(code) => return Err(format!("동영상 재생 실패 ({code})")),
                MpvUpdate::TimePos(seconds) if seconds.is_finite() && seconds >= 0. => {
                    self.position_ms = Some((seconds * 1000.).round() as i32);
                }
                MpvUpdate::Duration(seconds) if seconds.is_finite() && seconds > 0. => {
                    self.duration_ms = Some(((seconds * 1000.).round() as i32).max(1));
                }
                MpvUpdate::FileLoaded => {
                    if let Some(gl) = &self.gl {
                        gl.check_video(&self.player)?;
                        continue;
                    }
                    // An audio-only MP4 would otherwise loop without a frame.
                    if self
                        .player
                        .get_prop_string("current-tracks/video/id")
                        .is_none()
                    {
                        self.stop();
                        return Err("재생할 영상 트랙이 없어요.".into());
                    }
                    self.loaded = true;
                    self.audio = self
                        .player
                        .get_prop_string("current-tracks/audio/id")
                        .is_some();
                }
                _ => {}
            }
        }
        if let Some(gl) = &self.gl {
            self.loaded = gl.ready();
        }
        if !self.loaded || unsafe { (self.api.update)(self.ctx) } & UPDATE_FRAME == 0 {
            return Ok(false);
        }
        let mut info = FrameInfo::default();
        let param = Param::value(NEXT_FRAME_INFO, &mut info);
        let result = unsafe { (self.api.get_info)(self.ctx, param) };
        if result < 0 {
            return Err(format!("mpv 프레임 조회 실패 ({result})"));
        }
        Ok(info.flags & FRAME_PRESENT != 0)
    }

    /// Render straight into a caller-owned RGB0 surface, making the fourth
    /// byte opaque for RGBA consumers. For SIMD, prefer 64-byte alignment.
    pub fn render(
        &mut self,
        width: u32,
        height: u32,
        mut stride: usize,
        bytes: &mut [u8],
    ) -> Result<(), String> {
        if self.gl.is_some() {
            return Err("OpenGL 출력이 필요해요.".into());
        }
        let len = stride
            .checked_mul(height as usize)
            .ok_or("잘못된 영상 크기")?;
        if width == 0
            || height == 0
            || len > bytes.len()
            || len > c_int::MAX as usize
            || stride / 4 < width as usize
            || stride % 4 != 0
            || bytes.as_ptr().align_offset(4) != 0
        {
            return Err("잘못된 영상 버퍼".into());
        }
        let mut size = [width as c_int, height as c_int];
        let mut params = [
            Param::value(SW_SIZE, &mut size),
            Param {
                kind: SW_FORMAT,
                data: c"rgb0".as_ptr().cast_mut().cast(),
            },
            Param::value(SW_STRIDE, &mut stride),
            Param {
                kind: SW_POINTER,
                data: bytes.as_mut_ptr().cast(),
            },
            Param::END,
        ];
        // All pointers are valid for this synchronous render. The default
        // blocking presentation mode lets mpv pace the frame against audio.
        let result = unsafe { (self.api.render)(self.ctx, params.as_mut_ptr()) };
        if result < 0 {
            return Err(format!("mpv 화면 출력 실패 ({result})"));
        }
        for pixel in bytes[..len].chunks_exact_mut(4) {
            pixel[3] = 255;
        }
        Ok(())
    }
}

impl Drop for EmbeddedPlayer {
    fn drop(&mut self) {
        unsafe {
            (self.api.set_update)(self.ctx, None, null_mut());
            if self.gl.is_some() && (self.api.update)(self.ctx) & UPDATE_FRAME != 0 {
                // Acknowledge a last queued flip before tearing the VO down.
                // No target, presentation or wait for its timestamp is needed.
                let mut skip = 1i32;
                let mut block = 0i32;
                let mut params = [
                    Param::value(gl::SKIP_RENDERING, &mut skip),
                    Param::value(gl::BLOCK_FOR_TARGET_TIME, &mut block),
                    Param::END,
                ];
                (self.api.render)(self.ctx, params.as_mut_ptr());
            }
            (self.api.free)(self.ctx);
        }
        // MpvPlayer then removes the event callback and destroys the handle
        // before the callback allocation falls out of scope.
    }
}
