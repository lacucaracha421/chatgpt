//! Local manga management goes through the same per-computer settings as Tauri.
use crate::{asset_actions::Library, Comics, Trial};
use app_lib::library::native_manga::LocalAction;
use slint::ComponentHandle;
use std::rc::Rc;

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    let ui = app.global::<Comics>();
    let weak = app.as_weak();
    ui.on_local_action(move |op, mut value| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        if !ui.get_editable()
            || ui.get_local_busy()
            || ui.get_saving()
            || app.get_private_mode()
            || app.get_catalog_error()
        {
            return;
        }
        let Some(config) = super::comics::machine_file() else {
            ui.set_local_message("이 PC의 설정 경로 확인 필요".into());
            return;
        };
        let in_local = app.get_comics_open()
            && ui.get_source() == 2
            && ui.get_selected() < 0
            && !ui.get_loading();
        let request = match op.as_str() {
            "status" if app.get_settings_open() => LocalAction::Status,
            "folder" if app.get_settings_open() || in_local => {
                if value.is_empty() {
                    let Some(path) = rfd::FileDialog::new()
                        .set_title("망가 폴더 선택")
                        .pick_folder()
                    else {
                        return;
                    };
                    let Some(path) = path.to_str() else {
                        ui.set_local_message("폴더 경로 확인 필요".into());
                        return;
                    };
                    value = path.into();
                }
                LocalAction::SetRoot(value.to_string())
            }
            "scan" if in_local => LocalAction::Scan,
            "cover" if in_local => {
                LocalAction::Covers((!value.is_empty()).then(|| vec![value.to_string()]))
            }
            _ => return,
        };
        let refresh = !matches!(request, LocalAction::Status);
        ui.set_local_busy(true);
        ui.set_local_message(Default::default());
        ui.set_local_retry(false);
        library.catalog_write(
            &app,
            move |editor| editor.inner.pc_local_manga(config, request),
            move |app, result| {
                let ui = app.global::<Comics>();
                ui.set_local_busy(false);
                let retry = match result {
                    Ok(status) => {
                        ui.set_local_root(status.root.unwrap_or_default().into());
                        ui.set_local_other(status.other.unwrap_or_default().into());
                        ui.set_local_message(status.message.into());
                        if refresh {
                            ui.invoke_local_changed();
                        }
                        status.failed
                    }
                    Err(error) => {
                        ui.set_local_message(error.into());
                        true
                    }
                };
                if retry && op == "cover" {
                    ui.set_local_retry(true);
                    ui.set_retry_id(value);
                }
            },
        );
    });
}
