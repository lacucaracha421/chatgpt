//! Per-machine pet settings shared by the settings page, tray and floating window.
use crate::{library::machine_settings, pet_archive};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Mutex};

pub mod native;
pub const BUILTIN: &str = "kim-pine";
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
