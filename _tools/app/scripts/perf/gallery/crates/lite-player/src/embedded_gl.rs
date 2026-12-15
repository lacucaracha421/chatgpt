//! mpv/render_gl.h and the asynchronous subset of mpv/client.h. The UI
//! thread must never wait for commands that might in turn wait for a frame.
use super::{load_sym, EmbeddedPlayer, MpvHandle, MpvPlayer, Param};
use crate::{MpvEvent, MpvEventProperty, MPV_EVENT_PROPERTY_CHANGE, MPV_FORMAT_INT64};
use std::cell::Cell;
use std::ffi::{c_char, c_int, c_void, CStr, CString};

pub(super) const OPTIONS: &[(&str, &str)] = &[
    // Let mpv schedule frames without waiting for presentation in render().
    ("video-timing-offset", "0"),
    // Software decoding needs no auxiliary GPU device or interop probes.
    ("gpu-hwdec-interop", "no"),
    ("gpu-shader-cache", "no"),
];

pub(super) const OPENGL_INIT_PARAMS: c_int = 2;
const OPENGL_FBO: c_int = 3;
const BLOCK_FOR_TARGET_TIME: c_int = 12;
const GET_PROPERTY_REPLY: c_int = 3;
const COMMAND_REPLY: c_int = 5;
const VIDEO: u64 = 1;
const AUDIO: u64 = 2;
const WIDTH: u64 = 3;
const HEIGHT: u64 = 4;
const SOURCE_WIDTH: u64 = 5;
const SOURCE_HEIGHT: u64 = 6;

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
    source: (Option<u32>, Option<u32>),
    size: (Option<u32>, Option<u32>),
    error: Cell<Option<c_int>>,
}

impl State {
    pub(super) fn new(player: &MpvPlayer) -> Result<Self, String> {
        let module = player.api.module.0;
        for (id, name) in [
            (SOURCE_WIDTH, c"current-tracks/video/demux-w"),
            (SOURCE_HEIGHT, c"current-tracks/video/demux-h"),
            (WIDTH, c"dwidth"),
            (HEIGHT, c"dheight"),
            (AUDIO, c"current-tracks/audio/id"),
        ] {
            let result = unsafe {
                (player.api.observe_property)(player.handle, id, name.as_ptr(), MPV_FORMAT_INT64)
            };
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
            size: (None, None),
            error: Cell::new(None),
        })
    }

    fn command(&self, player: &MpvPlayer, args: &[&str]) {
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
            return Err("새 영상에는 새 재생 화면이 필요해요.".into());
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
                // Copy the number before the next mpv_wait_event invalidates it.
                let prop = unsafe { &*event.data.cast::<MpvEventProperty>() };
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
