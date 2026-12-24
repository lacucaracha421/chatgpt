//! Keep errors and panics that a window without a console would lose.
use std::{
    fs::{self, File, OpenOptions},
    os::windows::io::IntoRawHandle,
    path::{Path, PathBuf},
};
use windows::Win32::{
    Foundation::HANDLE,
    System::Console::{GetStdHandle, SetStdHandle, STD_ERROR_HANDLE},
};

const LIMIT: u64 = 1024 * 1024;

pub fn path() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    base.is_absolute()
        .then(|| base.join("com.lakomics.desktop/logs/pc-errors.log"))
}

/// A run with no closing line ended without reaching the end of `main`.
pub struct Log;

impl Drop for Log {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            stamp("종료");
        }
    }
}

/// Record a step of closing. The last one shows where a stuck exit stopped.
pub fn note(what: &str) {
    stamp(what);
}

fn stamp(what: &str) {
    eprintln!(
        "[{}] {what} · {} · {}",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        std::process::id(),
        env!("CARGO_PKG_VERSION")
    );
}

/// Send standard error to the log file. A terminal, a check or a parent process
/// that already collects it keeps its own output.
pub fn attach() -> Option<Log> {
    let taken = unsafe { GetStdHandle(STD_ERROR_HANDLE) }.is_ok_and(|h| !h.is_invalid());
    if taken {
        return None;
    }
    let file = open(&path()?).ok()?;
    unsafe { SetStdHandle(STD_ERROR_HANDLE, HANDLE(file.into_raw_handle())) }.ok()?;
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        stamp("비정상 오류");
        report(info);
    }));
    stamp("시작");
    Some(Log)
}

fn open(path: &Path) -> std::io::Result<File> {
    fs::create_dir_all(path.parent().unwrap())?;
    if fs::metadata(path).is_ok_and(|m| m.len() > LIMIT) {
        // Another process may still hold the file. Then keep appending.
        let _ = fs::rename(path, path.with_extension("old.log"));
    }
    OpenOptions::new().create(true).append(true).open(path)
}
