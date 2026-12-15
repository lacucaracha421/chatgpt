//! Optional sound for the fixed four-second, 24 fps gallery fixture.
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const FPS: i32 = 24;
const FRAMES: i32 = 4 * FPS;
const SAMPLE_RATE: usize = 48_000;
const FRAME_BYTES: usize = SAMPLE_RATE * 2 / FPS as usize;
const PCM_BYTES: usize = FRAME_BYTES * FRAMES as usize;

// Decode once, off the UI thread. Only the UI can start actual playback.
fn decode(clip: &Path) -> io::Result<Vec<u8>> {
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
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(clip)
        .args([
            "-map", "0:a:0", "-vn", "-ac", "1", "-ar", "48000", "-t", "4", "-f", "s16le", "pipe:1",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut pcm = vec![0; PCM_BYTES];
        stdout.take(PCM_BYTES as u64).read_exact(&mut pcm)?;
        Ok::<_, io::Error>(pcm)
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(result
                    .err()
                    .unwrap_or_else(|| io::ErrorKind::TimedOut.into()));
            }
        }
    };
    let pcm = reader
        .join()
        .map_err(|_| io::Error::other("PCM reader stopped"))??;
    if !status?.success() || pcm.iter().all(|&v| v == 0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid gallery audio",
        ));
    }
    Ok(pcm)
}

/// Offline fixture check. Never opens a playback device.
pub fn check(clip: &Path) -> io::Result<()> {
    decode(clip).map(drop)
}

pub struct Playback {
    clip: PathBuf,
    worker: Option<JoinHandle<io::Result<Vec<u8>>>>,
    pcm: Option<Vec<u8>>,
    output: Option<output::Stream>,
    start: Option<(i32, Instant)>,
    failed: bool,
}

impl Playback {
    pub fn new(clip: PathBuf) -> Self {
        Self {
            clip,
            worker: None,
            pcm: None,
            output: None,
            start: None,
            failed: false,
        }
    }

    pub fn failed(&self) -> bool {
        self.failed
    }

    /// Frame 1 starts at sample 0. Pass false for enabled on mute or focus loss.
    pub fn update(&mut self, frame_number: i32, paused: bool, enabled: bool) {
        if !enabled || paused || frame_number <= 0 || self.failed {
            self.output.take();
            self.start = None;
            return;
        }
        if self.pcm.is_none() {
            if let Some(worker) = &self.worker {
                if !worker.is_finished() {
                    return;
                }
                self.pcm = self.worker.take().unwrap().join().ok().and_then(Result::ok);
                if self.pcm.is_none() {
                    self.failed = true;
                    return;
                }
            } else {
                let clip = self.clip.clone();
                self.worker = Some(thread::spawn(move || decode(&clip)));
                return;
            }
        }

        // Queue only the remainder of this cycle. Restart at the displayed
        // frame on resume, loop, or when rendering falls behind the sound.
        let frame = frame_number - 1;
        if let Some((first, when)) = self.start {
            let elapsed = when.elapsed().as_secs_f64() * f64::from(FPS);
            if first / FRAMES == frame / FRAMES && (elapsed - f64::from(frame - first)).abs() < 4.0
            {
                return;
            }
        }
        self.output.take();
        let offset = (frame % FRAMES) as usize * FRAME_BYTES;
        let samples = &self.pcm.as_ref().unwrap()[offset..];
        self.output = output::Stream::play(samples);
        self.failed = self.output.is_none();
        self.start = Some((frame, Instant::now()));
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.output.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(windows)]
mod output {
    use std::{ffi::c_void, mem::size_of, ptr};

    type Device = *mut c_void;

    #[repr(C, packed)]
    struct Format {
        tag: u16,
        channels: u16,
        rate: u32,
        bytes_per_second: u32,
        align: u16,
        bits: u16,
        extra: u16,
    }

    #[repr(C, packed)]
    #[derive(Default)]
    struct Header {
        data: *mut u8,
        length: u32,
        recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut Header,
        reserved: usize,
    }

    const SIZE: u32 = size_of::<Header>() as u32;

    #[link(name = "winmm")]
    extern "system" {
        fn waveOutOpen(
            out: *mut Device,
            id: u32,
            format: *const Format,
            callback: usize,
            instance: usize,
            flags: u32,
        ) -> u32;
        fn waveOutPrepareHeader(out: Device, header: *mut Header, size: u32) -> u32;
        fn waveOutWrite(out: Device, header: *mut Header, size: u32) -> u32;
        fn waveOutReset(out: Device) -> u32;
        fn waveOutUnprepareHeader(out: Device, header: *mut Header, size: u32) -> u32;
        fn waveOutClose(out: Device) -> u32;
    }

    struct Buffer {
        header: Header,
        _samples: Vec<u8>,
    }

    pub struct Stream {
        device: Device,
        buffer: *mut Buffer,
    }

    impl Stream {
        pub fn play(samples: &[u8]) -> Option<Self> {
            let format = Format {
                tag: 1,
                channels: 1,
                rate: super::SAMPLE_RATE as u32,
                bytes_per_second: super::SAMPLE_RATE as u32 * 2,
                align: 2,
                bits: 16,
                extra: 0,
            };
            let mut data = samples.to_vec();
            let header = Header {
                data: data.as_mut_ptr(),
                length: data.len() as u32,
                ..Header::default()
            };
            let storage = Box::new(Buffer {
                header,
                _samples: data,
            });
            let mut device = ptr::null_mut();
            // SAFETY: PCM WAVEFORMATEX is valid throughout open. WAVE_MAPPER
            // selects the default output, with no callbacks or volume changes.
            unsafe {
                if waveOutOpen(&mut device, u32::MAX, &format, 0, 0, 0) != 0 {
                    return None;
                }
                // Both allocations stay fixed, without Rust references to the
                // driver-owned header until successful unprepare in Drop.
                let buffer = Box::into_raw(storage);
                let header = ptr::addr_of_mut!((*buffer).header);
                if waveOutPrepareHeader(device, header, SIZE) != 0 {
                    waveOutClose(device);
                    drop(Box::from_raw(buffer));
                    return None;
                }
                let stream = Self { device, buffer };
                (waveOutWrite(device, header, SIZE) == 0).then_some(stream)
            }
        }
    }

    impl Drop for Stream {
        fn drop(&mut self) {
            // SAFETY: Stream exclusively owns a successfully prepared header.
            // Reset flushes queued samples before unprepare. If a driver refuses
            // to return its buffer, keep that allocation alive to avoid a UAF.
            unsafe {
                waveOutReset(self.device);
                let header = ptr::addr_of_mut!((*self.buffer).header);
                if waveOutUnprepareHeader(self.device, header, SIZE) == 0 {
                    drop(Box::from_raw(self.buffer));
                }
                waveOutClose(self.device);
            }
        }
    }
}

#[cfg(not(windows))]
mod output {
    pub struct Stream;

    impl Stream {
        pub fn play(_: &[u8]) -> Option<Self> {
            None
        }
    }
}
