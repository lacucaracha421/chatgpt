//! Native entry points into the existing encrypted notes vault. Never accept
//! a storage target, device PIN verifier, or an alternate vault path from UI.
use super::{super::notes, MemoEditor};

impl MemoEditor {
    pub fn pc_generate_note_key() -> Result<String, String> {
        notes::generate_key().map_err(|e| e.to_string())
    }

    pub fn pc_open_notes(&self, recovery: Option<&str>) -> Result<(), String> {
        let state = match recovery {
            Some(key) => self.0.notes_unlock(key),
            None => self.0.notes_unlock_keyring(),
        }
        .map_err(|e| e.to_string())?;
        if !state.unlocked {
            return Err(if state.keyring_locked {
                "기기 키 저장소 잠김"
            } else {
                "저장된 키 없음 · 기존 복구키 입력 또는 처음 사용 선택"
            }
            .into());
        }
        Ok(())
    }

    /// None asks for the device PIN. A one-time check for the recovery key
    /// must not leave the secret list unlocked afterwards.
    pub fn pc_reveal_note_key(&self, pin: &str) -> Result<Option<String>, String> {
        if !pin.is_empty() {
            let result = self
                .0
                .notes_secret_unlock(pin)
                .and_then(|_| self.0.notes_recovery_key());
            self.0.notes_secret_lock();
            return result.map(Some).map_err(|e| e.to_string());
        }
        match self.0.notes_recovery_key() {
            Ok(key) => Ok(Some(key)),
            Err(notes::Error::Message(notes::PIN_REQUIRED_TEXT)) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Library;
    #[test]
    fn native_recovery_display_obeys_the_device_pin() {
        let dir = tempfile::tempdir().unwrap();
        let editor = MemoEditor(Library::open(dir.path()).unwrap());
        assert!(editor.pc_open_notes(None).is_err());
        let key = MemoEditor::pc_generate_note_key().unwrap();
        editor.pc_open_notes(Some(&key)).unwrap();
        editor.pc_open_notes(None).unwrap();
        assert!(editor.pc_reveal_note_key("").unwrap().as_ref() == Some(&key));
        editor.0.notes_secret_set_pin("4372").unwrap();
        editor.0.notes_secret_lock();
        assert!(editor.pc_reveal_note_key("").unwrap().is_none());
        assert!(editor.pc_reveal_note_key("4372").unwrap().as_ref() == Some(&key));
        assert!(!editor.0.notes_secret_status().unwrap().unlocked);
    }
}
