use super::MemoEditor;
#[path = "structure.rs"]
mod structure;
use crate::library::{
    character_hub::Series,
    error::LibraryError,
    models::{ClassificationKind, CreateClassification},
    Library,
};

impl MemoEditor {
    pub fn create_child_series(
        &self,
        parent_id: &str,
        parent_name: &str,
        name: &str,
    ) -> Result<String, &'static str> {
        const FAILED: &str = "하위 시리즈를 만들지 못했어요.";
        // Keep the folder, its authority intent and the series registration atomic.
        let mut db = self.0.connection().map_err(|_| FAILED)?;
        let tx = db.transaction().map_err(|_| FAILED)?;
        let valid: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM classification_entries e
                 WHERE e.id=?1 AND e.name=?2 AND (e.parent_id IS NULL OR
                    EXISTS(SELECT 1 FROM character_series WHERE classification_id=e.id)
                    OR EXISTS(SELECT 1 FROM classification_containers WHERE classification_id=e.id)))",
                [parent_id, parent_name],
                |r| r.get(0),
            )
            .map_err(|_| FAILED)?;
        if !valid {
            return Err("상위 시리즈가 변경됐어요. 다시 선택해 주세요.");
        }
        let child = Library::create_classification_on(
            &tx,
            CreateClassification {
                kind: ClassificationKind::Tag,
                name: name.into(),
                parent_id: Some(parent_id.into()),
            },
        )
        .map_err(|err| match err {
            LibraryError::DuplicateClassificationName => "같은 이름의 폴더가 이미 있어요.",
            LibraryError::EmptyClassificationName => "새 시리즈 이름을 입력해 주세요.",
            _ => FAILED,
        })?;
        Library::save_character_series_on(
            &tx,
            Series {
                classification_id: child.id.clone(),
                hero_asset_id: None,
                auto_classify: true,
            },
        )
        .map_err(|_| FAILED)?;
        tx.commit().map_err(|_| FAILED)?;
        Ok(child.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn child_is_registered_under_the_previewed_parent_or_rolled_back() {
        let dir = tempfile::tempdir().unwrap();
        let editor = MemoEditor(Library::open(dir.path()).unwrap());
        let root = editor
            .0
            .create_classification(CreateClassification {
                kind: ClassificationKind::Root,
                name: "Series".into(),
                parent_id: None,
            })
            .unwrap();
        editor.edit_series("register", &root.id, "", "").unwrap();
        let create = || editor.create_child_series(&root.id, &root.name, "  Part 2  ");
        let db = rusqlite::Connection::open(dir.path().join("library.sqlite")).unwrap();
        db.execute_batch(
            "CREATE TRIGGER fail_series BEFORE INSERT ON character_series
            BEGIN SELECT RAISE(ABORT, 'registration failed'); END;",
        )
        .unwrap();
        assert!(create().is_err());
        db.execute_batch("DROP TRIGGER fail_series").unwrap();
        let id = create().unwrap();
        assert!(editor
            .0
            .list_classifications()
            .unwrap()
            .iter()
            .any(|row| row.id == id
                && row.name == "Part 2"
                && row.parent_id.as_ref() == Some(&root.id)));
        assert!(editor
            .0
            .character_series()
            .unwrap()
            .iter()
            .any(|s| s.classification_id == id && s.auto_classify && s.hero_asset_id.is_none()));
    }
}
