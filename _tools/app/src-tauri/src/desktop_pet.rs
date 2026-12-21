//! Per-machine pet settings shared by the settings page, tray and floating window.
use crate::{library::machine_settings, pet_archive, pet_window};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager};

pub mod native;
pub const BUILTIN: &str = "kim-pine";
const CHANGED: &str = "desktop-pet://changed";
// All changes run on the blocking pool; never hold this lock on the window thread.
static CHANGES: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playback {
    pub speed: u16,
    pub repeat: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub enabled: bool,
    pub pet_id: String,
    pub size: u32,
    pub follow_lakomics: bool,
    pub motions: BTreeMap<u8, Playback>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            pet_id: BUILTIN.into(),
            size: 192,
            follow_lakomics: true,
            motions: BTreeMap::new(),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Patch {
    enabled: Option<bool>,
    pet_id: Option<String>,
    size: Option<u32>,
    follow_lakomics: Option<bool>,
    motions: Option<BTreeMap<u8, Playback>>,
}

impl Settings {
    fn normalize(&mut self, app: &AppHandle) {
        self.normalize_with(|id| pet_archive::exists(app, id));
    }

    fn normalize_with(&mut self, exists: impl FnOnce(&str) -> bool) {
        if self.pet_id != BUILTIN && !exists(&self.pet_id) {
            self.pet_id = BUILTIN.into();
        }
        self.size = self.size.clamp(96, 288);
        self.motions
            .retain(|row, playback| *row < 9 && (50..=200).contains(&playback.speed));
    }

    fn apply(&mut self, patch: Patch) {
        if let Some(id) = patch.pet_id {
            self.pet_id = id;
        }
        if let Some(enabled) = patch.enabled {
            self.enabled = enabled;
        }
        if let Some(size) = patch.size {
            self.size = size;
        }
        if let Some(follow) = patch.follow_lakomics {
            self.follow_lakomics = follow;
        }
        if let Some(motions) = patch.motions {
            self.motions.extend(motions);
        }
    }
}

fn change(
    app: &AppHandle,
    patch: impl FnOnce(&Settings) -> Option<Patch>,
) -> Result<Settings, String> {
    let _guard = CHANGES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let path = app
        .path()
        .app_config_dir()
        .map_err(|_| "설정 폴더를 찾지 못했습니다.")?
        .join("library-machine.json");
    let mut current =
        machine_settings::desktop_pet(&path).map_err(|_| "펫 설정을 열지 못했습니다.")?;
    current.normalize(app);
    let Some(update) = patch(&current) else {
        return Ok(current);
    };
    let mut next = current.clone();
    next.apply(update);
    next.normalize(app);
    if current.enabled != next.enabled || current.size != next.size {
        pet_window::sync(app, next.enabled, next.size)?;
    }
    if machine_settings::set_desktop_pet(&path, &next).is_err() {
        let _ = pet_window::sync(app, current.enabled, current.size);
        return Err("펫 설정을 저장하지 못했습니다.".into());
    }
    let _ = app.emit(CHANGED, &next);
    Ok(next)
}

pub(crate) fn toggle(app: &AppHandle) -> Result<(), String> {
    change(app, |s| {
        Some(Patch {
            enabled: Some(!s.enabled),
            ..Default::default()
        })
    })
    .map(|_| ())
}

pub(crate) fn setup(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = CHANGES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Ok(dir) = app.path().app_config_dir() else {
            return;
        };
        let Ok(settings) = machine_settings::desktop_pet(&dir.join("library-machine.json")) else {
            return;
        };
        if settings.enabled && pet_window::sync(&app, true, settings.size.clamp(96, 288)).is_err() {
            eprintln!("Could not restore the desktop pet window");
        }
    });
}

#[tauri::command]
pub(crate) async fn desktop_pet_settings(
    app: AppHandle,
    window: tauri::WebviewWindow,
    patch: Option<Patch>,
) -> Result<Settings, String> {
    if patch.is_some() && window.label() != "main" {
        return Err("메인 창에서 펫 설정을 변경해 주세요.".into());
    }
    tauri::async_runtime::spawn_blocking(move || change(&app, |_| patch))
        .await
        .map_err(|_| "펫 설정을 적용하지 못했습니다.".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_changes_keep_the_selected_playback_and_other_machine_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library-machine.json");
        std::fs::write(&path, r#"{"other":123}"#).unwrap();
        let mut settings = machine_settings::desktop_pet(&path).unwrap();
        assert!(!settings.enabled);
        settings.apply(
            serde_json::from_str(r#"{"motions":{"7":{"speed":125,"repeat":true}}}"#).unwrap(),
        );
        settings.apply(Patch {
            enabled: Some(true),
            ..Default::default()
        });
        machine_settings::set_desktop_pet(&path, &settings).unwrap();
        let saved = machine_settings::desktop_pet(&path).unwrap();
        assert!(saved.enabled && saved.motions[&7].repeat);
        assert_eq!(saved.motions[&7].speed, 125);
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(json["other"], 123);
    }
}
