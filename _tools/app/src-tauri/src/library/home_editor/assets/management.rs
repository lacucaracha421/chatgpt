//! Sidebar edits use the same local transactions as the desktop library.
use super::{characters, edit_error, LibraryError, MemoEditor, READ_ERROR, STALE, UNSUPPORTED};
use crate::library::models::{ClassificationKind, CreateAlbum, CreateClassification};
use rusqlite::OptionalExtension;

fn problem(error: LibraryError) -> &'static str {
    use LibraryError::*;
    match error {
        DuplicateClassificationName | DuplicateAlbumName => "같은 위치에 같은 이름이 있습니다.",
        EmptyClassificationName | EmptyAlbumName => "이름을 입력하십시오.",
        ClassificationCycle | AlbumCycle | InvalidClassificationParent => {
            "선택한 위치로 이동할 수 없습니다."
        }
        ProtectedClassification => "오리지널 기본 영역은 변경할 수 없습니다.",
        LikesAlbumProtected => "좋아요 앨범은 삭제할 수 없습니다.",
        ContainerClassificationMove => "분류함은 최상위에만 만들 수 있습니다.",
        ClassificationHasChildren | AlbumHasChildren => "하위 항목을 먼저 옮기거나 삭제하십시오.",
        other => edit_error(other),
    }
}

impl MemoEditor {
    pub fn create_asset_album(&self, name: &str) -> Result<String, &'static str> {
        self.0
            .create_album(CreateAlbum {
                name: name.into(),
                parent_id: None,
            })
            .map(|album| album.id)
            .map_err(problem)
    }

    fn pin_asset_folder(&self, id: &str, enabled: bool) -> Result<(), &'static str> {
        #[derive(Default, serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Display {
            classification_order_ids: Vec<String>,
            pinned_classification_ids: Vec<String>,
        }
        let raw: Option<String> = self
            .0
            .connection()
            .map_err(problem)?
            .query_row(
                "SELECT value FROM notes_state WHERE key='pickerDisplay'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| READ_ERROR)?;
        let mut display: Display = raw
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .map_err(|_| READ_ERROR)?
            .unwrap_or_default();
        let pins = &mut display.pinned_classification_ids;
        if enabled && !pins.iter().any(|p| p == id) {
            pins.push(id.into());
        }
        if !enabled {
            pins.retain(|p| p != id);
        }
        self.0
            .save_picker_display(
                display.classification_order_ids,
                display.pinned_classification_ids,
            )
            .map_err(problem)
    }

    /// The id is empty only for top-level creation. For a child it identifies
    /// the parent. Reject a stale dialog before applying a destructive action.
    pub fn manage_asset_tree(
        &self,
        album: bool,
        op: &str,
        id: &str,
        expected: &str,
        value: &str,
        color: &str,
    ) -> Result<(), &'static str> {
        if !id.is_empty() {
            let sql = if album {
                "SELECT name FROM albums WHERE id=?1"
            } else {
                "SELECT name FROM classification_entries WHERE id=?1"
            };
            let current: Option<String> = self
                .0
                .connection()
                .map_err(problem)?
                .query_row(sql, [id], |r| r.get(0))
                .optional()
                .map_err(|_| READ_ERROR)?;
            if current.as_deref() != Some(expected) {
                return Err(STALE);
            }
        } else if op != "create" {
            return Err(STALE);
        }
        let parent_id = (!id.is_empty()).then(|| id.to_owned());
        let arg = (!value.is_empty()).then_some(value);
        let color = (!color.is_empty()).then_some(color);
        match (album, op) {
            (true, "create") => self
                .0
                .create_album(CreateAlbum {
                    name: value.into(),
                    parent_id,
                })
                .map(|_| ()),
            (false, "create") => self
                .0
                .create_classification(CreateClassification {
                    kind: if parent_id.is_some() {
                        ClassificationKind::Tag
                    } else {
                        ClassificationKind::Root
                    },
                    name: value.into(),
                    parent_id,
                })
                .map(|_| ()),
            (true, "rename") => self.0.rename_album(id, value),
            (false, "rename") => self.0.rename_classification(id, value),
            (true, "move") => self.0.move_album(id, arg),
            (false, "move") => self.0.move_classification(id, arg),
            (true, "delete") => self.0.delete_album(id),
            (false, "delete") => self.0.delete_classification(id),
            (true, "appearance") => self.0.update_album_appearance(id, arg, color),
            (false, "appearance") => self.0.update_classification_appearance(id, arg, color),
            (false, "pin" | "unpin") => return self.pin_asset_folder(id, op == "pin"),
            (false, "container" | "uncontainer") => {
                return self
                    .0
                    .set_character_container(id, op == "container")
                    .map_err(|e| match e {
                        characters::Error::Invalid(reason) => reason,
                        _ => "분류함 설정 변경 실패",
                    })
            }
            _ => return Err(UNSUPPORTED),
        }
        .map_err(problem)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sidebar_rejects_stale_deletion_and_keeps_folder_order_when_pinning() {
        let temp = tempfile::tempdir().unwrap();
        let editor = MemoEditor(crate::library::Library::open(temp.path()).unwrap());
        editor
            .manage_asset_tree(false, "create", "", "", "Day", "")
            .unwrap();
        let id = editor
            .0
            .list_classifications()
            .unwrap()
            .into_iter()
            .find(|r| r.name == "Day")
            .unwrap()
            .id;
        editor
            .0
            .save_picker_display(vec![id.clone()], vec![])
            .unwrap();
        editor
            .manage_asset_tree(false, "pin", &id, "Day", "", "")
            .unwrap();
        let raw: String = editor
            .0
            .connection()
            .unwrap()
            .query_row(
                "SELECT value FROM notes_state WHERE key='pickerDisplay'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let d: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(d["classificationOrderIds"][0], id);
        assert_eq!(d["pinnedClassificationIds"][0], id);
        editor
            .manage_asset_tree(false, "rename", &id, "Day", "Night", "")
            .unwrap();
        assert_eq!(
            editor.manage_asset_tree(false, "delete", &id, "Day", "", ""),
            Err(STALE)
        );
        editor
            .manage_asset_tree(false, "delete", &id, "Night", "", "")
            .unwrap();
    }
}
