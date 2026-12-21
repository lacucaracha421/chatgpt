//! Native entry points into the existing encrypted notes vault. Never accept
//! a storage target, device PIN verifier, or an alternate vault path from UI.
use super::{super::notes, MemoEditor};
use serde_json::{json, Value};

fn as_text(error: notes::Error) -> String {
    match error {
        notes::Error::Text(value) if value.starts_with("PIN") => value
            .split_once('초')
            .map(|(before, _)| format!("{before}초 후 다시 시도"))
            .unwrap_or_else(|| "PIN 입력 횟수 초과".to_owned()),
        notes::Error::Message(notes::SECRET_LOCKED_TEXT) => "암호 메모 잠금 해제 필요".into(),
        other => other.to_string(),
    }
}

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
            return result.map(Some).map_err(as_text);
        }
        match self.0.notes_recovery_key() {
            Ok(key) => Ok(Some(key)),
            Err(notes::Error::Message(notes::PIN_REQUIRED_TEXT)) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
}

impl MemoEditor {
    pub fn pc_export_notes(&self, path: &std::path::Path) -> Result<usize, String> {
        use std::io::Write;
        let backup = self.0.notes_export().map_err(as_text)?;
        let bytes = serde_json::to_vec(&backup).map_err(|_| "메모 백업 생성 실패")?;
        if bytes.len() > notes::MAX_BACKUP_BYTES {
            return Err("메모 백업 용량 제한 초과 · 최대 64 MiB".into());
        }
        // Keep an existing backup intact if the drive fills up while saving.
        let mut file = tempfile::NamedTempFile::new_in(path.parent().ok_or("저장 경로 확인 필요")?)
            .map_err(|_| "메모 백업 파일 생성 실패")?;
        file.write_all(&bytes)
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| "메모 백업 쓰기 실패")?;
        file.persist(path).map_err(|_| "메모 백업 저장 실패")?;
        Ok(backup.count())
    }
    pub fn pc_import_notes(&self, path: &std::path::Path) -> Result<usize, String> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|_| "메모 백업 열기 실패")?
            .take(notes::MAX_BACKUP_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "메모 백업 읽기 실패")?;
        if bytes.len() > notes::MAX_BACKUP_BYTES {
            return Err("메모 백업 용량 제한 초과 · 최대 64 MiB".into());
        }
        let backup: notes::Backup =
            serde_json::from_slice(&bytes).map_err(|_| "메모 백업 형식 확인 필요")?;
        let count = backup.count();
        self.0.notes_import(backup).map_err(as_text)?;
        Ok(count)
    }

    pub fn pc_lock_secrets(&self) {
        self.0.notes_secret_lock();
    }
    pub fn pc_touch_secrets(&self) -> bool {
        self.0.notes_secret_touch()
    }

    pub fn pc_secret_notes(&self, op: &str, arg: Value) -> Result<Value, String> {
        let library = &self.0;
        let text = |k: &str| arg[k].as_str().unwrap_or_default();
        let pin = text("pin");
        let mut saved = String::new();
        let mut copied = false;
        let state = match op {
            "status" => {
                let status = library.notes_secret_status().map_err(as_text)?;
                return Ok(json!({"gate":if status.pin_set{"unlock"}else{"set"}}));
            }
            "set" => library.notes_secret_set_pin(pin),
            "unlock" => library.notes_secret_unlock(pin),
            "reset" => library.notes_secret_reset_pin(text("key"), pin),
            "resolve" | "dismiss" => {
                if !library.notes_secret_touch() {
                    return Err("암호 메모 잠금 해제 필요".into());
                }
                let id = text("id");
                let rev = arg["revision"].as_i64().ok_or("변경 이력 확인 필요")?;
                let note = library
                    .notes_state()
                    .map_err(as_text)?
                    .notes
                    .into_iter()
                    .find(|n| {
                        n.id == id
                            && n.content.kind() == "secret"
                            && !n.redacted
                            && n.local_revision == rev
                    })
                    .ok_or("암호 메모 다시 열기 필요")?;
                if op == "resolve" && note.conflict {
                    library.notes_resolve(id, rev, true)
                } else if op == "dismiss" && note.conflict_copy && !note.conflict {
                    library.notes_dismiss_conflict_copy(id).map_err(as_text)?;
                    library.notes_state()
                } else {
                    return Err("충돌 상태 다시 확인 필요".into());
                }
            }
            "save" | "trash" | "restore" => {
                if !library.notes_secret_touch() {
                    return Err("암호 메모 잠금 해제 필요".into());
                }
                let id = text("id");
                let new = id.is_empty();
                let mut revision = 0;
                if !new {
                    let old = library
                        .notes_state()
                        .map_err(as_text)?
                        .notes
                        .into_iter()
                        .find(|n| {
                            n.id == id
                                && n.content.kind() == "secret"
                                && !n.read_only
                                && !n.redacted
                                && !n.conflict
                                && n.content.deleted == (op == "restore")
                        })
                        .ok_or("암호 메모 상태 확인 필요")?;
                    revision = arg["revision"].as_i64().ok_or("변경 이력 확인 필요")?;
                    if old.local_revision != revision {
                        return Err("다른 기기에서 변경 · 다시 열기 필요".into());
                    }
                } else if op != "save" {
                    return Err("메모 선택 필요".into());
                }
                let new_id = || uuid::Uuid::new_v4().to_string();
                let mut request =
                    json!({"id":if new{new_id()}else{id.to_owned()},"expectedRevision":revision});
                if op == "save" {
                    let mut fields = arg["fields"].as_array().cloned().ok_or("항목 확인 필요")?;
                    let mut last = String::new();
                    for field in &mut fields {
                        if field["id"].as_str().unwrap_or_default().is_empty() {
                            field["id"] = new_id().into();
                            field["order"] = notes::home::next_order(&last).into();
                        }
                        last = field["order"]
                            .as_str()
                            .ok_or("항목 순서 확인 필요")?
                            .to_owned();
                    }
                    request["type"] = "secret".into();
                    request["fields"] = fields.into();
                    request["title"] = text("title").into();
                    request["memo"] = text("memo").into();
                } else {
                    request["deleted"] = (op == "trash").into();
                }
                let draft: notes::Draft =
                    serde_json::from_value(request).map_err(|_| "항목 형식 확인 필요")?;
                let changed = library.notes_save(draft).map_err(as_text)?;
                copied = changed.copied_to.is_some();
                saved = changed.copied_to.unwrap_or(changed.id);
                library.notes_state()
            }
            _ => return Err("지원하지 않는 작업".into()),
        }
        .map_err(as_text)?;
        if !state.unlocked || !library.notes_secret_touch() {
            return Err("암호 메모 잠금 해제 필요".into());
        }
        let mut notes = state
            .notes
            .into_iter()
            .filter(|n| n.content.kind() == "secret" && !n.redacted)
            .collect::<Vec<_>>();
        notes.sort_by(|a, b| {
            a.content
                .deleted
                .cmp(&b.content.deleted)
                .then_with(|| b.content.updated_at.cmp(&a.content.updated_at))
        });
        Ok(json!({"notes":notes,"saved":saved,"copied":copied}))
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

    #[test]
    fn backup_import_keeps_concealed_notes_separate_and_adds_copies() {
        let dir = tempfile::tempdir().unwrap();
        let editor = MemoEditor(Library::open(dir.path()).unwrap());
        editor
            .pc_open_notes(Some(&MemoEditor::pc_generate_note_key().unwrap()))
            .unwrap();
        let id=editor.apply(json!({"op":"note","type":"text","id":"","revision":0,"title":"빠른 메모","body":"fixture hidden preview","concealed":true})).unwrap();
        let file = dir.path().join("test.lakonotes");
        assert_eq!(editor.pc_export_notes(&file).unwrap(), 1);
        assert!(!std::fs::read_to_string(&file)
            .unwrap()
            .contains("fixture hidden preview"));
        assert_eq!(editor.pc_import_notes(&file).unwrap(), 1);
        let snap = editor.snapshot().unwrap();
        assert!(snap.board.is_empty() && snap.quick.is_empty());
        assert_eq!(snap.concealed.len(), 2);
        let row = snap.concealed.iter().find(|n| n["id"] == id).unwrap();
        editor
            .apply(json!({"op":"note","id":id,"revision":row["localRevision"],"concealed":false}))
            .unwrap();
        let snap = editor.snapshot().unwrap();
        assert_eq!(snap.board.len(), 1);
        assert_eq!(snap.concealed.len(), 1);
        assert_eq!(snap.quick, "fixture hidden preview");
    }
    #[test]
    fn private_field_round_trip_does_not_enter_home() {
        let dir = tempfile::tempdir().unwrap();
        let editor = MemoEditor(Library::open(dir.path()).unwrap());
        let key = MemoEditor::pc_generate_note_key().unwrap();
        editor.pc_open_notes(Some(&key)).unwrap();
        assert_eq!(
            editor.pc_secret_notes("status", Value::Null).unwrap()["gate"],
            "set"
        );
        editor
            .pc_secret_notes("set", json!({"pin":"8376"}))
            .unwrap();
        let r=editor.pc_secret_notes("save",json!({"title":"시험 계정","memo":"개인","fields":[{"label":"계정","value":"example"},{"label":"항목","value":"sample"}]})).unwrap();
        let row = &r["notes"][0];
        let id = row["id"].clone();
        let revision = row["localRevision"].clone();
        assert_eq!(row["fields"][1]["value"], "sample");
        assert_ne!(row["fields"][0]["id"], row["fields"][1]["id"]);
        assert!(editor.snapshot().unwrap().board.is_empty());
        editor.pc_lock_secrets();
        let cmd = json!({"id":id,"revision":revision});
        assert!(editor.pc_secret_notes("trash", cmd.clone()).is_err());
        editor
            .pc_secret_notes("reset", json!({"key":key,"pin":"3287"}))
            .unwrap();
        editor.pc_lock_secrets();
        assert_eq!(
            editor
                .pc_secret_notes("unlock", json!({"pin":"3287"}))
                .unwrap()["notes"][0]["id"],
            id
        );
        let trashed = editor.pc_secret_notes("trash", cmd).unwrap();
        assert_eq!(trashed["notes"][0]["deleted"], true);
        let restored = editor
            .pc_secret_notes(
                "restore",
                json!({"id":id,"revision":trashed["notes"][0]["localRevision"]}),
            )
            .unwrap();
        assert_eq!(restored["notes"][0]["fields"][0]["label"], "계정");
        editor.pc_lock_secrets();
    }
}
