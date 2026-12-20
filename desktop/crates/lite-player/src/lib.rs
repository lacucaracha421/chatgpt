//! Shared Windows libmpv bindings for Lite Play and in-process playback.
mod embedded;
pub use embedded::{EmbeddedPlayer, SoundPlayer, VideoDecoder};

use std::ffi::{c_char, c_double, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::{FreeLibrary, HMODULE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_MPV_WAKEUP: u32 = WM_APP + 10;

const MPV_FORMAT_FLAG: c_int = 3;
const MPV_FORMAT_INT64: c_int = 4;
const MPV_FORMAT_DOUBLE: c_int = 5;

const MPV_EVENT_NONE: c_int = 0;
const MPV_EVENT_END_FILE: c_int = 7;
const MPV_EVENT_FILE_LOADED: c_int = 8;
const MPV_EVENT_PROPERTY_CHANGE: c_int = 22;

const MPV_END_FILE_REASON_ERROR: c_int = 4;
const PROP_EOF: u64 = 10;

pub const PROP_TIME_POS: u64 = 1;
pub const PROP_DURATION: u64 = 2;
pub const PROP_PAUSE: u64 = 3;
pub const PROP_VOLUME: u64 = 4;
pub const PROP_MUTE: u64 = 5;
pub const PROP_SPEED: u64 = 6;
pub const PROP_SUB_VISIBILITY: u64 = 7;
pub const PROP_OSD_WIDTH: u64 = 8;
pub const PROP_OSD_HEIGHT: u64 = 9;

#[repr(C)]
struct MpvHandle {
    _private: [u8; 0],
}

#[repr(C)]
struct MpvEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct MpvEventProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct MpvEventEndFile {
    reason: c_int,
    error: c_int,
}

type FnMpvCreate = unsafe extern "C" fn() -> *mut MpvHandle;
type FnMpvInitialize = unsafe extern "C" fn(*mut MpvHandle) -> c_int;
type FnMpvTerminateDestroy = unsafe extern "C" fn(*mut MpvHandle);
type FnMpvSetOptionString =
    unsafe extern "C" fn(*mut MpvHandle, *const c_char, *const c_char) -> c_int;
type FnMpvSetOption =
    unsafe extern "C" fn(*mut MpvHandle, *const c_char, c_int, *mut c_void) -> c_int;
type FnMpvCommand = unsafe extern "C" fn(*mut MpvHandle, *const *const c_char) -> c_int;
type FnMpvSetProperty =
    unsafe extern "C" fn(*mut MpvHandle, *const c_char, c_int, *mut c_void) -> c_int;
type FnMpvSetPropertyString =
    unsafe extern "C" fn(*mut MpvHandle, *const c_char, *const c_char) -> c_int;
type FnMpvGetPropertyString = unsafe extern "C" fn(*mut MpvHandle, *const c_char) -> *mut c_char;
type FnMpvFree = unsafe extern "C" fn(*mut c_void);
type FnMpvObserveProperty =
    unsafe extern "C" fn(*mut MpvHandle, u64, *const c_char, c_int) -> c_int;
type FnMpvSetWakeupCallback =
    unsafe extern "C" fn(*mut MpvHandle, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void);
type FnMpvWaitEvent = unsafe extern "C" fn(*mut MpvHandle, c_double) -> *const MpvEvent;

struct Module(HMODULE);

struct MpvApi {
    module: Module,
    create: FnMpvCreate,
    initialize: FnMpvInitialize,
    terminate_destroy: FnMpvTerminateDestroy,
    set_option_string: FnMpvSetOptionString,
    set_option: FnMpvSetOption,
    command: FnMpvCommand,
    set_property: FnMpvSetProperty,
    set_property_string: FnMpvSetPropertyString,
    get_property_string: FnMpvGetPropertyString,
    free: FnMpvFree,
    observe_property: FnMpvObserveProperty,
    set_wakeup_callback: FnMpvSetWakeupCallback,
    wait_event: FnMpvWaitEvent,
}

impl Drop for Module {
    fn drop(&mut self) {
        unsafe {
            let _ = FreeLibrary(self.0);
        }
    }
}

unsafe fn load_sym<T>(module: HMODULE, name: &[u8]) -> Result<T, String> {
    let proc = GetProcAddress(module, PCSTR(name.as_ptr()))
        .ok_or_else(|| format!("libmpv 심볼 누락: {}", String::from_utf8_lossy(name)))?;
    Ok(std::mem::transmute_copy(&proc))
}

impl MpvApi {
    fn load() -> Result<Self, String> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("libmpv-2.dll"));
                candidates.push(dir.join("mpv-2.dll"));
                candidates.push(
                    dir.join("..")
                        .join("..")
                        .join("vendor")
                        .join("libmpv")
                        .join("libmpv-2.dll"),
                );
            }
        }
        candidates.push(PathBuf::from("libmpv-2.dll"));
        candidates.push(PathBuf::from("mpv-2.dll"));

        let mut loaded: Option<HMODULE> = None;
        for cand in &candidates {
            let wide: Vec<u16> = cand
                .as_os_str()
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            if let Ok(m) = unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) } {
                if !m.is_invalid() {
                    loaded = Some(m);
                    break;
                }
            }
        }

        let module = loaded.ok_or_else(|| {
            "libmpv-2.dll을 찾을 수 없습니다. lite-play.exe와 같은 폴더에 libmpv-2.dll을 두세요."
                .to_string()
        })?;

        Self::bind(module)
    }

    fn bind(module: HMODULE) -> Result<Self, String> {
        // Acquire ownership before resolving symbols so a partial load also unloads.
        let guard = Module(module);
        unsafe {
            Ok(Self {
                module: guard,
                create: load_sym(module, b"mpv_create\0")?,
                initialize: load_sym(module, b"mpv_initialize\0")?,
                terminate_destroy: load_sym(module, b"mpv_terminate_destroy\0")?,
                set_option_string: load_sym(module, b"mpv_set_option_string\0")?,
                set_option: load_sym(module, b"mpv_set_option\0")?,
                command: load_sym(module, b"mpv_command\0")?,
                set_property: load_sym(module, b"mpv_set_property\0")?,
                set_property_string: load_sym(module, b"mpv_set_property_string\0")?,
                get_property_string: load_sym(module, b"mpv_get_property_string\0")?,
                free: load_sym(module, b"mpv_free\0")?,
                observe_property: load_sym(module, b"mpv_observe_property\0")?,
                set_wakeup_callback: load_sym(module, b"mpv_set_wakeup_callback\0")?,
                wait_event: load_sym(module, b"mpv_wait_event\0")?,
            })
        }
    }
}

unsafe extern "C" fn mpv_wakeup_cb(ctx: *mut c_void) {
    let hwnd = HWND(ctx);
    let _ = PostMessageW(hwnd, WM_APP_MPV_WAKEUP, WPARAM(0), LPARAM(0));
}

pub enum MpvUpdate {
    FileLoaded,
    EndOfFile,
    PlaybackError(i32),
    TimePos(f64),
    Duration(f64),
    Pause(bool),
    Volume(f64),
    Mute(bool),
    Speed(f64),
    SubVisibility(bool),
    OsdWidth(i64),
    OsdHeight(i64),
}

pub struct MpvPlayer {
    api: MpvApi,
    handle: *mut MpvHandle,
    active_vo: String,
}

impl MpvPlayer {
    pub fn new(
        main_hwnd: HWND,
        video_hwnd: HWND,
        hwdec: bool,
        high_quality_gpu: bool,
        rtx_vsr: bool,
        volume: f64,
        muted: bool,
    ) -> Result<Self, String> {
        let api = MpvApi::load()?;

        let init_with_vo = |api: &MpvApi, vo: &str, hq: bool| -> Result<*mut MpvHandle, c_int> {
            let handle = unsafe { (api.create)() };
            if handle.is_null() {
                return Err(-1);
            }
            let set_opt = |name: &str, value: &str| {
                if let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) {
                    unsafe {
                        (api.set_option_string)(handle, n.as_ptr(), v.as_ptr());
                    }
                }
            };

            let mut wid: i64 = video_hwnd.0 as isize as i64;
            unsafe {
                let name = CString::new("wid").unwrap();
                (api.set_option)(
                    handle,
                    name.as_ptr(),
                    MPV_FORMAT_INT64,
                    &mut wid as *mut i64 as *mut c_void,
                );
            }

            set_opt("vo", vo);
            set_opt("gpu-api", "d3d11");
            set_opt("gpu-context", "d3d11");
            // Prefer zero-copy D3D11VA first, then NVIDIA NVDEC (Blackwell 10-bit 4:2:2), then safe fallback.
            let hwdec_str = if !hwdec {
                "no"
            } else if rtx_vsr {
                "d3d11va"
            } else {
                "d3d11va,nvdec,auto-safe"
            };
            set_opt("hwdec", hwdec_str);

            if hq {
                set_opt("scale", "ewa_lanczossharp");
                set_opt("cscale", "ewa_lanczossharp");
                set_opt("dscale", "mitchell");
                set_opt("dither-depth", "auto");
                set_opt("target-colorspace-hint", "auto");
                set_opt("tone-mapping", "bt.2446a");
            }

            set_opt("keep-open", "yes");
            set_opt("osc", "no");
            set_opt("osd-level", "0");
            set_opt("input-default-bindings", "no");
            set_opt("input-vo-keyboard", "no");
            set_opt("input-cursor", "no");
            set_opt("sub-auto", "fuzzy");
            set_opt("sub-font", "Pretendard");
            set_opt("sub-codepage", "utf8:cp949");
            set_opt("volume-max", "150");
            set_opt("background-color", "#0b0b0b");

            let res = unsafe { (api.initialize)(handle) };
            if res < 0 {
                unsafe {
                    (api.terminate_destroy)(handle);
                }
                Err(res)
            } else {
                Ok(handle)
            }
        };

        let (handle, active_vo) = if high_quality_gpu {
            match init_with_vo(&api, "gpu-next", true) {
                Ok(h) => (h, "gpu-next".to_string()),
                Err(_) => {
                    let h = init_with_vo(&api, "gpu", false)
                        .map_err(|code| format!("mpv_initialize 실패 (code {code})"))?;
                    (h, "gpu".to_string())
                }
            }
        } else {
            let h = init_with_vo(&api, "gpu", false)
                .map_err(|code| format!("mpv_initialize 실패 (code {code})"))?;
            (h, "gpu".to_string())
        };

        let player = Self {
            api,
            handle,
            active_vo,
        };

        player.set_volume(volume);
        player.set_mute(muted);
        if rtx_vsr && hwdec {
            player.set_rtx_vsr(true);
        }

        // keep-open pauses on the last frame instead of unloading the file.
        player.observe(PROP_EOF, "eof-reached", MPV_FORMAT_FLAG);
        player.observe(PROP_TIME_POS, "time-pos", MPV_FORMAT_DOUBLE);
        player.observe(PROP_DURATION, "duration", MPV_FORMAT_DOUBLE);
        player.observe(PROP_PAUSE, "pause", MPV_FORMAT_FLAG);
        player.observe(PROP_VOLUME, "volume", MPV_FORMAT_DOUBLE);
        player.observe(PROP_MUTE, "mute", MPV_FORMAT_FLAG);
        player.observe(PROP_SPEED, "speed", MPV_FORMAT_DOUBLE);
        player.observe(PROP_SUB_VISIBILITY, "sub-visibility", MPV_FORMAT_FLAG);
        player.observe(PROP_OSD_WIDTH, "osd-width", MPV_FORMAT_INT64);
        player.observe(PROP_OSD_HEIGHT, "osd-height", MPV_FORMAT_INT64);

        unsafe {
            (player.api.set_wakeup_callback)(player.handle, Some(mpv_wakeup_cb), main_hwnd.0);
        }

        Ok(player)
    }

    fn observe(&self, id: u64, name: &str, format: c_int) {
        if let Ok(n) = CString::new(name) {
            unsafe {
                (self.api.observe_property)(self.handle, id, n.as_ptr(), format);
            }
        }
    }

    fn command(&self, args: &[&str]) -> bool {
        let cstrings: Vec<CString> = args.iter().filter_map(|a| CString::new(*a).ok()).collect();
        if cstrings.len() != args.len() {
            return false;
        }
        let mut ptrs: Vec<*const c_char> = cstrings.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        unsafe { (self.api.command)(self.handle, ptrs.as_ptr()) >= 0 }
    }

    pub fn load_file(&self, path: &Path) -> bool {
        let s = path.to_string_lossy();
        if !self.command(&["loadfile", &s, "replace"]) {
            return false;
        }
        self.set_pause(false);
        true
    }

    pub fn add_subtitle(&self, path: &Path) -> bool {
        let s = path.to_string_lossy();
        if !self.command(&["sub-add", &s, "select"]) {
            return false;
        }
        self.set_sub_visibility(true);
        true
    }

    pub fn set_pause(&self, paused: bool) {
        self.set_flag("pause", paused);
    }

    pub fn toggle_pause(&self) {
        self.command(&["cycle", "pause"]);
    }

    pub fn seek_relative(&self, seconds: f64) {
        let s = format!("{seconds:.3}");
        self.command(&["seek", &s, "relative"]);
    }

    pub fn seek_absolute(&self, seconds: f64) {
        let s = format!("{:.3}", seconds.max(0.0));
        self.command(&["seek", &s, "absolute", "exact"]);
    }

    pub fn frame_step(&self, forward: bool) {
        self.command(&[if forward {
            "frame-step"
        } else {
            "frame-back-step"
        }]);
    }

    pub fn set_volume(&self, vol: f64) {
        let clamped = vol.clamp(0.0, 150.0);
        self.set_double("volume", clamped);
    }

    pub fn set_mute(&self, muted: bool) {
        self.set_flag("mute", muted);
    }

    pub fn set_speed(&self, speed: f64) {
        self.set_double("speed", speed.clamp(0.25, 4.0));
    }

    pub fn set_sub_visibility(&self, visible: bool) {
        self.set_flag("sub-visibility", visible);
    }

    pub fn set_sub_delay(&self, delay_secs: f64) {
        self.set_double("sub-delay", delay_secs);
    }

    pub fn cycle_sub(&self) {
        self.command(&["cycle", "sub"]);
    }

    pub fn cycle_audio(&self) {
        self.command(&["cycle", "audio"]);
    }

    pub fn set_hwdec(&self, enabled: bool, rtx_vsr: bool) {
        let mode = if !enabled {
            "no"
        } else if rtx_vsr {
            "d3d11va"
        } else {
            "d3d11va,nvdec,auto-safe"
        };
        self.set_prop_str("hwdec", mode);
    }

    pub fn wake_vo_redraw(&self) {
        // Light no-op overlay poke wakes mpv's VO thread even when paused so wid resize completes immediately.
        self.command(&["osd-overlay", "2", "none", ""]);
    }

    fn vsr_filter_present(&self) -> bool {
        self.get_prop_string("vf")
            .is_some_and(|v| v.contains("@litevsr:"))
    }

    pub fn set_rtx_vsr(&self, enabled: bool) -> bool {
        if enabled == self.vsr_filter_present() {
            return true;
        }
        if enabled {
            self.command(&["vf", "add", "@litevsr:d3d11vpp=scaling-mode=nvidia"])
        } else {
            self.command(&["vf", "remove", "@litevsr"])
        }
    }

    pub fn query_playback_info(&self, rtx_vsr: bool) -> String {
        let hw = self
            .get_prop_string("hwdec-current")
            .filter(|s| !s.is_empty() && s != "no")
            .map(|s| format!("HW: {s}"))
            .unwrap_or_else(|| "SW (CPU)".to_string());
        let vcodec = self
            .get_prop_string("video-codec")
            .and_then(|s| s.split_whitespace().next().map(|t| t.to_ascii_uppercase()))
            .unwrap_or_else(|| "-".to_string());
        let w = self.get_prop_string("width").unwrap_or_default();
        let h = self.get_prop_string("height").unwrap_or_default();
        let res = if !w.is_empty() && !h.is_empty() {
            format!("{w}×{h}")
        } else {
            "-".to_string()
        };
        let fps = self
            .get_prop_string("estimated-vf-fps")
            .or_else(|| self.get_prop_string("container-fps"))
            .and_then(|s| s.parse::<f64>().ok())
            .map(|f| format!("{f:.1}fps"))
            .unwrap_or_else(|| "-".to_string());
        let prim = self
            .get_prop_string("video-params/primaries")
            .unwrap_or_default();
        let trc = self
            .get_prop_string("video-params/gamma")
            .unwrap_or_default();
        let is_hdr = prim.contains("2020") || trc.contains("pq") || trc.contains("hlg");
        let hdr_tag = if is_hdr { "  ·  HDR" } else { "" };
        let vsr_tag = if !rtx_vsr {
            ""
        } else if self.vsr_filter_present() && hw == "HW: d3d11va" {
            "  ·  VSR 필터"
        } else {
            "  ·  VSR 대기"
        };
        let dropped = self
            .get_prop_string("frame-drop-count")
            .unwrap_or_else(|| "-".into());
        let decoded = self
            .get_prop_string("decoder-frame-drop-count")
            .unwrap_or_else(|| "-".into());
        let acodec = self
            .get_prop_string("audio-codec-name")
            .map(|s| format!("  ·  Audio: {}", s.to_ascii_uppercase()))
            .unwrap_or_default();

        format!(
            "{hw}  ·  {vcodec} {res} @ {fps}{hdr_tag}  ·  VO: {}{vsr_tag}{acodec}  ·  드롭(출력/디코딩) {dropped}/{decoded}",
            self.active_vo
        )
    }

    /// Hook for future real-time translated subtitles using mpv's native ASS OSD overlay.
    #[allow(dead_code)]
    pub fn set_translation_overlay(&self, ass_events: Option<&str>) {
        match ass_events {
            Some(text) if !text.is_empty() => {
                self.command(&["osd-overlay", "1", "ass-events", text]);
            }
            _ => {
                self.command(&["osd-overlay", "1", "none", ""]);
            }
        }
    }

    #[allow(dead_code)]
    pub fn get_prop_string(&self, name: &str) -> Option<String> {
        let n = CString::new(name).ok()?;
        unsafe {
            let ptr = (self.api.get_property_string)(self.handle, n.as_ptr());
            if ptr.is_null() {
                return None;
            }
            let s = CStr::from_ptr(ptr).to_string_lossy().into_owned();
            (self.api.free)(ptr as *mut c_void);
            Some(s)
        }
    }

    fn set_flag(&self, name: &str, value: bool) {
        if let Ok(n) = CString::new(name) {
            let mut v: c_int = if value { 1 } else { 0 };
            unsafe {
                (self.api.set_property)(
                    self.handle,
                    n.as_ptr(),
                    MPV_FORMAT_FLAG,
                    &mut v as *mut c_int as *mut c_void,
                );
            }
        }
    }

    fn set_double(&self, name: &str, value: f64) {
        if let Ok(n) = CString::new(name) {
            let mut v = value;
            unsafe {
                (self.api.set_property)(
                    self.handle,
                    n.as_ptr(),
                    MPV_FORMAT_DOUBLE,
                    &mut v as *mut f64 as *mut c_void,
                );
            }
        }
    }

    fn set_prop_str(&self, name: &str, value: &str) -> bool {
        if let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) {
            unsafe { (self.api.set_property_string)(self.handle, n.as_ptr(), v.as_ptr()) >= 0 }
        } else {
            false
        }
    }

    pub fn drain_events(&self) -> Vec<MpvUpdate> {
        self.drain_events_with(|_| {})
    }

    fn drain_events_with(&self, mut visit: impl FnMut(&MpvEvent)) -> Vec<MpvUpdate> {
        let mut out = Vec::new();
        loop {
            let ev_ptr = unsafe { (self.api.wait_event)(self.handle, 0.0) };
            if ev_ptr.is_null() {
                break;
            }
            let ev = unsafe { &*ev_ptr };
            if ev.event_id == MPV_EVENT_NONE {
                break;
            }
            visit(ev);
            match ev.event_id {
                MPV_EVENT_FILE_LOADED => out.push(MpvUpdate::FileLoaded),
                MPV_EVENT_END_FILE => {
                    if !ev.data.is_null() {
                        let ef = unsafe { &*(ev.data as *const MpvEventEndFile) };
                        if ef.reason == MPV_END_FILE_REASON_ERROR {
                            out.push(MpvUpdate::PlaybackError(ef.error));
                        }
                    }
                }
                MPV_EVENT_PROPERTY_CHANGE => {
                    if ev.data.is_null() {
                        continue;
                    }
                    let prop = unsafe { &*(ev.data as *const MpvEventProperty) };
                    if prop.data.is_null() {
                        continue;
                    }
                    match (ev.reply_userdata, prop.format) {
                        (PROP_TIME_POS, MPV_FORMAT_DOUBLE) => {
                            let v = unsafe { *(prop.data as *const f64) };
                            out.push(MpvUpdate::TimePos(v));
                        }
                        (PROP_DURATION, MPV_FORMAT_DOUBLE) => {
                            let v = unsafe { *(prop.data as *const f64) };
                            out.push(MpvUpdate::Duration(v));
                        }
                        (PROP_EOF, MPV_FORMAT_FLAG) => {
                            if unsafe { *(prop.data as *const c_int) != 0 } {
                                out.push(MpvUpdate::EndOfFile);
                            }
                        }
                        (PROP_PAUSE, MPV_FORMAT_FLAG) => {
                            let v = unsafe { *(prop.data as *const c_int) != 0 };
                            out.push(MpvUpdate::Pause(v));
                        }
                        (PROP_VOLUME, MPV_FORMAT_DOUBLE) => {
                            let v = unsafe { *(prop.data as *const f64) };
                            out.push(MpvUpdate::Volume(v));
                        }
                        (PROP_MUTE, MPV_FORMAT_FLAG) => {
                            let v = unsafe { *(prop.data as *const c_int) != 0 };
                            out.push(MpvUpdate::Mute(v));
                        }
                        (PROP_SPEED, MPV_FORMAT_DOUBLE) => {
                            let v = unsafe { *(prop.data as *const f64) };
                            out.push(MpvUpdate::Speed(v));
                        }
                        (PROP_SUB_VISIBILITY, MPV_FORMAT_FLAG) => {
                            let v = unsafe { *(prop.data as *const c_int) != 0 };
                            out.push(MpvUpdate::SubVisibility(v));
                        }
                        (PROP_OSD_WIDTH, MPV_FORMAT_INT64) => {
                            let v = unsafe { *(prop.data as *const i64) };
                            out.push(MpvUpdate::OsdWidth(v));
                        }
                        (PROP_OSD_HEIGHT, MPV_FORMAT_INT64) => {
                            let v = unsafe { *(prop.data as *const i64) };
                            out.push(MpvUpdate::OsdHeight(v));
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        out
    }
}

impl Drop for MpvPlayer {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                (self.api.set_wakeup_callback)(self.handle, None, std::ptr::null_mut());
                (self.api.terminate_destroy)(self.handle);
            }
            self.handle = std::ptr::null_mut();
        }
    }
}
