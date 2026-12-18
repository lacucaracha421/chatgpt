//! Local, single-image handoff. Only a Lite Clip history key crosses loopback.
//! The endpoint and a fresh capability are shared through the user's LocalAppData.
use crate::{home_notes::Editor, AssetActions, Transfer, Trial};
use slint::ComponentHandle;
use std::{
    fs,
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{mpsc, Arc},
    time::Duration,
};

pub(super) fn attach(app: &Trial, root: PathBuf, editor: Option<&Arc<Editor>>) -> io::Result<()> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?)
        .join("lite-suite/clip");
    fs::create_dir_all(&dir)?;
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let mut endpoint = [0u8; 18];
    endpoint[..2].copy_from_slice(&listener.local_addr()?.port().to_le_bytes());
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(algorithm: usize, buffer: *mut u8, count: u32, flags: u32) -> i32;
    }
    // BCRYPT_USE_SYSTEM_PREFERRED_RNG, 128 bits for this session only.
    if unsafe { BCryptGenRandom(0, endpoint[2..].as_mut_ptr(), 16, 2) } != 0 {
        return Err(io::Error::other("cannot initialize Lite Clip session"));
    }
    fs::write(dir.join("lakomics.session"), endpoint)?;
    let view = app.as_weak();
    let editor = editor.map(Arc::downgrade);
    std::thread::Builder::new()
        .name("lite-clip".into())
        .spawn(move || {
            while let Ok((mut stream, _)) = listener.accept() {
                let Ok(path) = receive(&mut stream, &endpoint[2..], &dir.join("history")) else {
                    continue;
                };
                let (tx, rx) = mpsc::sync_channel(1);
                if view
                    .upgrade_in_event_loop(move |app| {
                        let transfer = app.global::<Transfer>();
                        let ready = app.get_allow_asset_edit()
                            && !app.get_private_mode()
                            && !app.get_catalog_error()
                            && !app.get_loading()
                            && !app.get_folder_saving()
                            && !transfer.get_open()
                            && !transfer.get_saving()
                            && !app.global::<AssetActions>().get_busy();
                        if ready {
                            transfer.set_saving(true);
                        }
                        let _ = tx.send(ready);
                    })
                    .is_err()
                {
                    break;
                }
                if !rx.recv().unwrap_or(false) {
                    let _ = stream.write_all(b"B");
                    continue;
                }
                let writer = editor.as_ref().and_then(|w| w.upgrade());
                let result = match crate::asset_actions::editing::editor(Some(root.clone()), writer)
                {
                    Ok(editor) => {
                        let report = editor.inner.import_dropped(vec![path], None, |_| {});
                        if report.added == 1 {
                            b'A'
                        } else if report.duplicates == 1 {
                            b'D'
                        } else if report.reviews == 1 {
                            b'R'
                        } else {
                            b'F'
                        }
                    }
                    Err(_) => b'B',
                };
                let _ = view.upgrade_in_event_loop(move |app| {
                    app.global::<Transfer>().set_saving(false);
                    if result == b'A' {
                        app.set_folders_ready(false);
                        app.invoke_request_counts();
                        if app.get_private_mode() || app.get_current() >= 0 || app.get_loading() {
                            app.set_pending_refresh(true);
                        } else {
                            app.invoke_reload_assets();
                        }
                    }
                });
                let _ = stream.write_all(&[result]);
            }
        })?;
    Ok(())
}

fn receive(stream: &mut TcpStream, key: &[u8], history: &Path) -> io::Result<PathBuf> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut request = [0u8; 33];
    stream.read_exact(&mut request)?;
    if &request[..16] != key || !request[16..32].iter().all(u8::is_ascii_hexdigit) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let ext = match request[32] {
        b'P' => "png",
        b'W' => "webp",
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let name = std::str::from_utf8(&request[16..32]).unwrap();
    let path = history.join(format!("{name}.{ext}"));
    if !path.symlink_metadata()?.is_file() || !crate::library::local(&path.canonicalize()?) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(path)
}
