//! mpv/render_gl.h and the asynchronous subset of mpv/client.h. The UI
//! thread must never wait for commands that might in turn wait for a frame.
use super::{load_sym, EmbeddedPlayer, MpvHandle, MpvPlayer, Param};
use crate::{MpvEvent, MpvEventProperty, MPV_EVENT_PROPERTY_CHANGE, MPV_FORMAT_INT64};
use std::cell::Cell;
use std::ffi::{c_char, c_int, c_void, CStr, CString};

/// Windows gallery decoding policies. Copy mode also works in an OpenGL
/// context without D3D texture sharing. Direct NVDEC needs CUDA interop.
#[derive(Clone, Copy, Debug, Default)]
pub enum VideoDecoder {
    #[default]
    Balanced,
    Software,
    D3d11,
    Nvdec,
    NvdecCopy,
}

impl VideoDecoder {
    pub(super) fn options(self) -> impl Iterator<Item = (&'static str, &'static str)> {
        let (hwdec, codecs, interop) = match self {
            Self::Balanced => ("d3d11va-copy", "hevc,vp9,av1", "no"),
            Self::NvdecCopy => ("nvdec-copy,d3d11va-copy", "hevc,vp9,av1", "no"),
            Self::Software => ("no", "all", "no"),
            Self::D3d11 => ("d3d11va-copy", "all", "no"),
            Self::Nvdec => ("nvdec", "all", "cuda"),
        };
        [
            ("hwdec", hwdec),
            ("hwdec-codecs", codecs),
            ("gpu-hwdec-interop", interop),
            ("gpu-shader-cache", "no"),
        ]
        .into_iter()
        // Limit concurrent 4K copies without shrinking the codec's surface pool.
        .chain(matches!(self, Self::NvdecCopy).then_some(("hwdec-threads", "1")))
    }
}

pub(super) const OPENGL_INIT_PARAMS: c_int = 2;
const OPENGL_FBO: c_int = 3;
pub(super) const BLOCK_FOR_TARGET_TIME: c_int = 12;
pub(super) const SKIP_RENDERING: c_int = 13;
const GET_PROPERTY_REPLY: c_int = 3;
const COMMAND_REPLY: c_int = 5;
const VIDEO: u64 = 1;
// Keep observers distinct from PROP_TIME_POS and PROP_DURATION.
const AUDIO: u64 = 8;
const WIDTH: u64 = 3;
const HEIGHT: u64 = 4;
const SOURCE_WIDTH: u64 = 5;
const SOURCE_HEIGHT: u64 = 6;
const HWDEC_CURRENT: u64 = 7;
const MPV_FORMAT_STRING: c_int = 1;

#[repr(C)]
pub(super) struct Init {
    get_proc_address: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    ctx: *mut c_void,
}

impl Init {
    // mpv loads its entry points synchronously in mpv_render_context_create.
    pub(super) fn new(resolver: &&dyn Fn(&CStr) -> *const c_void) -> Self {
        Self {
            get_proc_address: resolve,
            ctx: std::ptr::from_ref(resolver).cast_mut().cast(),
        }
    }
}

unsafe extern "C" fn resolve(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    let resolver = *ctx.cast::<&dyn Fn(&CStr) -> *const c_void>();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        resolver(CStr::from_ptr(name))
    }))
    .unwrap_or(std::ptr::null())
    .cast_mut()
}

#[repr(C)]
struct Framebuffer {
    fbo: c_int,
    width: c_int,
    height: c_int,
    internal_format: c_int,
}

impl EmbeddedPlayer {
    /// mpv's last reported decoder. "no" means software decoding.
    /// None means the GL observation is unavailable or has yet to arrive.
    pub fn current_hwdec(&self) -> Option<&str> {
        self.gl.as_ref()?.hwdec.as_deref()
    }

    /// A provisional container size can differ from the decoded aspect.
    pub fn display_size_known(&self) -> bool {
        self.gl
            .as_ref()
            .is_some_and(|gl| matches!(gl.size, (Some(_), Some(_))))
    }

    /// Render the top image row at texture coordinate v=0.
    ///
    /// # Safety
    /// The original GL context must be current. Supply a complete, writable
    /// offscreen framebuffer with these dimensions. The host owns the FBO.
    pub unsafe fn render_gl(&mut self, fbo: u32, w: u32, h: u32) -> Result<(), String> {
        if self.gl.is_none() || fbo == 0 || w == 0 || h == 0 || w.max(h) > c_int::MAX as u32 {
            return Err("잘못된 OpenGL 영상 버퍼".into());
        }
        let mut target = Framebuffer {
            fbo: fbo as c_int,
            width: w as c_int,
            height: h as c_int,
            internal_format: 0,
        };
        let mut block: c_int = 0;
        let mut params = [
            Param::value(OPENGL_FBO, &mut target),
            Param::value(BLOCK_FOR_TARGET_TIME, &mut block),
            Param::END,
        ];
        let result = (self.api.render)(self.ctx, params.as_mut_ptr());
        if result < 0 {
            return Err(format!("mpv OpenGL 화면 출력 실패 ({result})"));
        }
        Ok(())
    }
}

pub(super) struct State {
    command_async: unsafe extern "C" fn(*mut MpvHandle, u64, *const *const c_char) -> c_int,
    get_async: unsafe extern "C" fn(*mut MpvHandle, u64, *const c_char, c_int) -> c_int,
    opened: bool,
    stopped: bool,
    pub(super) audio: bool,
    hwdec: Option<String>,
    source: (Option<u32>, Option<u32>),
    size: (Option<u32>, Option<u32>),
    error: Cell<Option<c_int>>,
}

impl State {
    pub(super) fn new(player: &MpvPlayer) -> Result<Self, String> {
        let module = player.api.module.0;
        for (id, name, format) in [
            (
                SOURCE_WIDTH,
                c"current-tracks/video/demux-w",
                MPV_FORMAT_INT64,
            ),
            (
                SOURCE_HEIGHT,
                c"current-tracks/video/demux-h",
                MPV_FORMAT_INT64,
            ),
            (WIDTH, c"dwidth", MPV_FORMAT_INT64),
            (HEIGHT, c"dheight", MPV_FORMAT_INT64),
            (AUDIO, c"current-tracks/audio/id", MPV_FORMAT_INT64),
            (HWDEC_CURRENT, c"hwdec-current", MPV_FORMAT_STRING),
        ] {
            let result =
                unsafe { (player.api.observe_property)(player.handle, id, name.as_ptr(), format) };
            if result < 0 {
                return Err(format!("mpv 영상 속성 등록 실패 ({result})"));
            }
        }
        Ok(Self {
            command_async: unsafe { load_sym(module, b"mpv_command_async\0")? },
            get_async: unsafe { load_sym(module, b"mpv_get_property_async\0")? },
            opened: false,
            stopped: false,
            source: (None, None),
            audio: false,
            hwdec: None,
            size: (None, None),
            error: Cell::new(None),
        })
    }

    pub(super) fn command(&self, player: &MpvPlayer, args: &[&str]) {
        // All dynamic arguments are validated paths or trusted option values.
        let strings: Vec<_> = args.iter().map(|arg| CString::new(*arg).unwrap()).collect();
        let mut argv: Vec<_> = strings.iter().map(|s| s.as_ptr()).collect();
        argv.push(std::ptr::null());
        let result = unsafe { (self.command_async)(player.handle, 0, argv.as_ptr()) };
        if result < 0 {
            self.error.set(Some(result));
        }
    }

    pub(super) fn load(
        &mut self,
        player: &MpvPlayer,
        path: &str,
        format: &str,
        muted: bool,
    ) -> Result<(), String> {
        // A fresh context per item fences late replies and pending frames.
        if self.opened || self.stopped {
            return Err("새 영상 재생 시 재생 화면을 다시 열어야 합니다.".into());
        }
        self.opened = true;
        // The bundled mpv (0.38+) takes per-file options after the playlist
        // index. Bind the demuxer to this load, avoiding a race with a setter.
        let opts = format!("demuxer-lavf-format={format}");
        self.command(player, &["loadfile", path, "replace", "-1", &opts]);
        if !muted {
            self.control(player, "mute", false);
        }
        self.check()
    }

    pub(super) fn control(&self, player: &MpvPlayer, key: &str, enabled: bool) {
        self.command(player, &["set", key, if enabled { "yes" } else { "no" }]);
    }

    pub(super) fn stop(&mut self, player: &MpvPlayer) {
        self.stopped = true;
        self.audio = false;
        self.hwdec = None;
        self.command(player, &["stop"]);
    }

    pub(super) fn check_video(&self, player: &MpvPlayer) -> Result<(), String> {
        // An audio-only file has no video configuration event.
        let result = unsafe {
            (self.get_async)(
                player.handle,
                VIDEO,
                c"current-tracks/video/id".as_ptr(),
                MPV_FORMAT_INT64,
            )
        };
        if result < 0 {
            return Err(format!("mpv 영상 트랙 조회 실패 ({result})"));
        }
        Ok(())
    }

    pub(super) fn visit(&mut self, event: &MpvEvent) {
        if self.stopped {
            return;
        }
        match event.event_id {
            COMMAND_REPLY if event.error < 0 => self.error.set(Some(event.error)),
            GET_PROPERTY_REPLY if event.reply_userdata == VIDEO => {
                if event.error < 0 {
                    self.error.set(Some(event.error));
                }
            }
            MPV_EVENT_PROPERTY_CHANGE if !event.data.is_null() => {
                // Copy event data before the next mpv_wait_event invalidates it.
                let prop = unsafe { &*event.data.cast::<MpvEventProperty>() };
                if event.reply_userdata == HWDEC_CURRENT {
                    self.hwdec = None;
                    if prop.format == MPV_FORMAT_STRING && !prop.data.is_null() {
                        // MPV_FORMAT_STRING data points to a char pointer.
                        let name = unsafe { *prop.data.cast::<*const c_char>() };
                        if !name.is_null() {
                            self.hwdec = unsafe { CStr::from_ptr(name) }
                                .to_str()
                                .ok()
                                .map(str::to_owned);
                        }
                    }
                    return;
                }
                let value = if prop.format == MPV_FORMAT_INT64 && !prop.data.is_null() {
                    u32::try_from(unsafe { *prop.data.cast::<i64>() })
                        .ok()
                        .filter(|v| *v > 0)
                } else {
                    None
                };
                match event.reply_userdata {
                    SOURCE_WIDTH => self.source.0 = value,
                    SOURCE_HEIGHT => self.source.1 = value,
                    WIDTH => self.size.0 = value,
                    HEIGHT => self.size.1 = value,
                    AUDIO => self.audio = value.is_some(),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    pub(super) fn check(&self) -> Result<(), String> {
        if let Some(code) = self.error.get() {
            return Err(format!("mpv 영상 재생 실패 ({code})"));
        }
        Ok(())
    }

    pub(super) fn ready(&self) -> bool {
        // The render update and PRESENT flag are authoritative. Waiting for
        // a property reply here can stall mpv until its first flip times out.
        self.opened && !self.stopped
    }

    pub(super) fn dimensions(&self) -> (Option<u32>, Option<u32>) {
        // Display dimensions can arrive only after the first presentation.
        // Start from container metadata, then honor rotation and pixel aspect.
        match self.size {
            (Some(_), Some(_)) => self.size,
            _ => self.source,
        }
    }
}
