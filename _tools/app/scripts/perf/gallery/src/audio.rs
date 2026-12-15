//! Verify the soundtrack for the fixed four-second, 24 fps gallery fixture.
use std::{
    io::{self, Read},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const FPS: i32 = 24;
const FRAMES: i32 = 4 * FPS;
const SAMPLE_RATE: usize = 48_000;
const FRAME_BYTES: usize = SAMPLE_RATE * 2 / FPS as usize;
const PCM_BYTES: usize = FRAME_BYTES * FRAMES as usize;

// Offline fixture validation is independent of the embedded player.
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
