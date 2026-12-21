//! The native asset picker and mutations share Home's exclusive desktop lease.
//! Use the same transactions and pending authority intents as desktop commands.
mod management;
mod transfer;

use super::MemoEditor;
use crate::library::{
    artists::{ArtistListQuery, ArtistSummary},
    characters::{self, CharacterMoveTarget},
    error::LibraryError,
    models::{AssetAlbumPatch, AssetClassificationPatch, SetAssetClassification},
};
use std::collections::HashMap;

type Targets = Vec<(String, String)>;
const READ_ERROR: &str = "목록 불러오기 실패 · 다시 시도하십시오.";
const STALE: &str = "선택한 항목이 변경됐습니다. 새로고침 후 다시 선택하십시오.";
const UNSUPPORTED: &str = "지원하지 않는 에셋 작업";

fn edit_error(error: LibraryError) -> &'static str {
    match error {
        LibraryError::AssetNotFound
        | LibraryError::ArtistNotFound
        | LibraryError::AlbumNotFound
        | LibraryError::ClassificationNotFound => STALE,
        LibraryError::LikesAlbumAmbiguous => {
            "좋아요 앨범이 여러 개입니다. 앨범 이름을 확인하십시오."
        }
        LibraryError::InvalidArtist(_) => "작가 이름 확인 필요",
        LibraryError::InvalidAssetSelection => "선택한 에셋에 적용할 수 없는 작업",
        _ => "변경 사항 저장 실패 · 다시 시도하십시오.",
    }
}

fn paths(rows: impl Iterator<Item = (String, String, Option<String>)>) -> Targets {
    let nodes: HashMap<_, _> = rows
        .map(|(id, name, parent)| (id, (name, parent)))
        .collect();
    nodes
        .keys()
        .map(|id| {
            let mut path = Vec::new();
            let mut node = nodes.get(id);
            while let Some((name, parent)) = node {
                if path.len() == nodes.len() {
                    break;
                }
                path.push(name.as_str());
                node = parent.as_ref().and_then(|key| nodes.get(key));
            }
            path.reverse();
            (id.clone(), path.join(" › "))
        })
        .collect()
}

fn artist_choice(artist: ArtistSummary) -> (String, String) {
    let handle = artist
        .keys
        .iter()
        .find(|key| !key.contains("://"))
        .map(|key| {
            if key.bytes().all(|c| c.is_ascii_digit()) {
                key.clone()
            } else {
                format!("@{key}")
            }
        })
        .or_else(|| {
            let url = url::Url::parse(artist.keys.first()?).ok()?;
            Some(url.host_str()?.trim_start_matches("www.").to_owned())
        });
    let label = match handle {
        Some(handle) if handle != artist.label => format!("{} · {handle}", artist.label),
        _ => artist.label,
    };
    (artist.id, label)
}

impl MemoEditor {
    /// Use the existing read-only gallery connection for cached translations.
    pub fn viewer_text(
        db: &rusqlite::Connection,
        id: &str,
    ) -> Option<crate::library::AssetImageText> {
        let payload: Option<String> = db
            .query_row(
                "SELECT payload FROM asset_image_text WHERE asset_id=?1",
                [id],
                |row| row.get(0),
            )
            .ok();
        payload
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .and_then(|value| crate::library::image_text::validate(&value))
    }

    /// Use the normal cloud binding, credential and local cache. Never submit a translation job.
    pub fn refresh_viewer_text(
        &self,
        id: &str,
    ) -> Result<Option<crate::library::AssetImageText>, &'static str> {
        self.0
            .refresh_asset_image_text(id)
            .map_err(|_| "저장된 번역 조회 실패")
    }

    pub fn set_viewer_poster(&self, id: &str, time_ms: u64) -> Result<(), &'static str> {
        self.0
            .set_video_thumbnail_from_frame(id, time_ms)
            .map(|_| ())
            .map_err(edit_error)
    }

    /// Only the three source fields shown by the PC inspector are editable.
    /// Compare the draft base under the exclusive desktop lease, then reuse
    /// the original validation, publication signals and the original publication date.
    pub fn edit_creator(
        &self,
        id: &str,
        expected: &[String; 3],
        values: [String; 3],
    ) -> Result<(), &'static str> {
        let asset = self.0.get_asset(id).map_err(edit_error)?;
        let stored = [
            asset.creator_name.unwrap_or_default(),
            asset.creator_handle.unwrap_or_default(),
            asset.creator_url.unwrap_or_default(),
        ];
        if &stored != expected {
            return Err(STALE);
        }
        let [name, handle, url] = values;
        self.0
            .update_asset_metadata(crate::library::models::AssetMetadataPatch {
                asset_id: id.to_owned(),
                source_published_at: asset.source_published_at,
                creator_name: Some(name),
                creator_handle: Some(handle),
                creator_url: Some(url),
            })
            .map(|_| ())
            .map_err(|error| match error {
                LibraryError::InvalidCreatorUrl => {
                    "제작자 URL은 http:// 또는 https://로 시작해야 합니다."
                }
                LibraryError::InvalidSourcePublishedAt => "기존 게시일 확인 필요",
                other => edit_error(other),
            })
    }

    /// Move a sibling without reparenting. Keep every other branch, hidden
    /// sibling and pinned ID in the desktop picker display preference.
    pub fn reorder_asset_folders(
        &self,
        source: &str,
        target: &str,
        after: bool,
        visible: &[String],
    ) -> Result<(), &'static str> {
        use rusqlite::OptionalExtension;
        #[derive(serde::Deserialize, Default)]
        #[serde(rename_all = "camelCase")]
        struct Display {
            classification_order_ids: Vec<String>,
            pinned_classification_ids: Vec<String>,
        }
        if source == target {
            return Err(STALE);
        }
        let db = self.0.connection().map_err(edit_error)?;
        let raw: Option<String> = db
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
        let mut siblings: Vec<String> = db
            .prepare(
                "SELECT id FROM classification_entries WHERE parent_id IS
            (SELECT parent_id FROM classification_entries WHERE id=?1)
            ORDER BY name COLLATE NOCASE,id",
            )
            .and_then(|mut q| q.query_map([source], |r| r.get(0))?.collect())
            .map_err(|_| READ_ERROR)?;
        drop(db);
        let order = &mut display.classification_order_ids;
        let ranks: HashMap<_, _> = order.iter().enumerate().map(|(i, id)| (id, i)).collect();
        siblings.sort_by_key(|id| ranks.get(id).copied().unwrap_or(usize::MAX));
        let shown: std::collections::HashSet<_> = visible.iter().map(String::as_str).collect();
        if !shown.contains(source)
            || !shown.contains(target)
            || !siblings
                .iter()
                .filter(|id| shown.contains(id.as_str()))
                .eq(visible.iter())
        {
            return Err(STALE);
        }
        siblings.retain(|id| id != source);
        let at = siblings.iter().position(|id| id == target).ok_or(STALE)?;
        siblings.insert(at + usize::from(after), source.to_owned());
        let replaced: std::collections::HashSet<_> = siblings.iter().collect();
        order.retain(|id| !replaced.contains(id));
        order.extend(siblings);
        self.0
            .save_picker_display(
                display.classification_order_ids,
                display.pinned_classification_ids,
            )
            .map_err(edit_error)
    }

    /// Resolve all destinations independently of the currently loaded gallery page.
    /// A character value is a one-element request array with the original fingerprint.
    pub fn asset_targets(&self, op: &str) -> Result<Targets, &'static str> {
        let mut choices = match op {
            "album-add" | "album-remove" => paths(
                self.0
                    .list_albums()
                    .map_err(|_| READ_ERROR)?
                    .into_iter()
                    .map(|row| (row.id, row.name, row.parent_id)),
            ),
            "folder-move" | "folder-add" | "folder-remove" | "character" => {
                let folders = paths(
                    self.0
                        .list_classifications()
                        .map_err(|_| READ_ERROR)?
                        .into_iter()
                        .map(|row| (row.id, row.name, row.parent_id)),
                );
                if op == "character" {
                    self.character_choices(folders)?
                } else {
                    folders
                }
            }
            "artist" => {
                let mut query = ArtistListQuery {
                    limit: Some(2000),
                    ..Default::default()
                };
                let mut choices = Vec::new();
                loop {
                    let page = self.0.list_artists(&query).map_err(|_| READ_ERROR)?;
                    if page.artists.is_empty() {
                        break;
                    }
                    query.offset += page.artists.len() as u32;
                    choices.extend(page.artists.into_iter().map(artist_choice));
                    if query.offset >= page.total {
                        break;
                    }
                }
                // Keep the artist picker's pinned and recent order.
                return Ok(choices);
            }
            _ => return Err(UNSUPPORTED),
        };
        choices.sort_unstable_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        Ok(choices)
    }

    fn character_choices(&self, folders: Targets) -> Result<Targets, &'static str> {
        let series: HashMap<_, _> = folders.into_iter().collect();
        let mut groups = HashMap::new();
        for group in self.0.all_character_groups().map_err(|_| READ_ERROR)? {
            for id in group.target_ids.into_iter().chain(group.extras_target_id) {
                groups.insert(id, group.name.clone());
            }
        }
        let targets = self.0.list_character_targets().map_err(|_| READ_ERROR)?;
        Ok(targets
            .into_iter()
            .filter_map(|target| {
                let path = series.get(target.series_classification_id.as_ref()?)?;
                let name = if target.role == "extras" {
                    "기타"
                } else {
                    &target.display_name
                };
                let label = match groups.get(&target.id) {
                    Some(group) => format!("{path} › {group} › {name}"),
                    None => format!("{path} › {name}"),
                };
                let request = serde_json::json!([{
                    "targetId": target.id, "expectedFingerprint": target.fingerprint
                }]);
                Some((request.to_string(), label))
            })
            .collect())
    }

    /// Return only the membership changes committed by this specific operation.
    pub fn change_album_membership(
        &self,
        op: &str,
        ids: &[String],
        target: &str,
    ) -> Result<Vec<String>, &'static str> {
        if ids.is_empty() {
            return Err("에셋 선택 필요");
        }
        let album = match op {
            "like" | "unlike" => self.0.ensure_likes_album().map_err(edit_error)?.id,
            "album-add" | "album-remove" => target.to_owned(),
            _ => return Err(UNSUPPORTED),
        };
        let add = matches!(op, "album-add" | "like");
        let mut changed = Vec::new();
        self.0
            .patch_asset_albums_recording(
                AssetAlbumPatch {
                    asset_ids: ids.to_vec(),
                    add_album_ids: if add { vec![album.clone()] } else { vec![] },
                    remove_album_ids: if add { vec![] } else { vec![album] },
                },
                |id| changed.push(id.to_owned()),
            )
            .map_err(edit_error)?;
        Ok(changed)
    }

    /// Called only on an explicit user action. Each command receives the whole
    /// selection so a rejected item aborts the batch in the desktop transaction.
    pub fn manage_assets(
        &self,
        op: &str,
        ids: &[String],
        target: &str,
    ) -> Result<(), &'static str> {
        if ids.is_empty() {
            return Err("에셋 선택 필요");
        }
        match op {
            "album-add" | "album-remove" | "like" | "unlike" => {
                return self.change_album_membership(op, ids, target).map(drop);
            }
            "folder-move" => self.0.set_asset_classification(SetAssetClassification {
                asset_ids: ids.to_vec(),
                classification_id: Some(target.to_owned()),
            }),
            "folder-add" | "folder-remove" => {
                self.0
                    .patch_asset_classifications(AssetClassificationPatch {
                        asset_ids: ids.to_vec(),
                        add_classification_ids: if op == "folder-add" {
                            vec![target.to_owned()]
                        } else {
                            vec![]
                        },
                        remove_classification_ids: if op == "folder-remove" {
                            vec![target.to_owned()]
                        } else {
                            vec![]
                        },
                    })
            }
            "artist" | "artist-new" => self
                .0
                .assign_assets_to_artist(
                    ids,
                    (op == "artist").then_some(target),
                    (op == "artist-new").then_some(target),
                )
                .map(|_| ()),
            "character" => {
                let targets: Vec<CharacterMoveTarget> =
                    serde_json::from_str(target).map_err(|_| STALE)?;
                return self
                    .0
                    .move_assets_to_characters(targets, ids.to_vec())
                    .map(|_| ())
                    .map_err(|error| match error {
                        characters::Error::Stale | characters::Error::NotFound => STALE,
                        characters::Error::Invalid(message) => message,
                        _ => {
                            "캐릭터 지정 실패. 선택한 에셋과 시리즈 폴더를 확인하십시오."
                        }
                    });
            }
            "trash" => self.0.trash_assets(ids),
            "restore" => self.0.restore_assets(ids),
            _ => return Err(UNSUPPORTED),
        }
        .map_err(edit_error)
    }
}

#[cfg(test)]
mod tests {
    use super::MemoEditor;
    use crate::library::{
        models::{
            ClassificationKind, CreateAlbum, CreateClassification, ImportSource,
            IngestMediaRequest, IngestOutcome,
        },
        Library,
    };

    fn selection() -> (tempfile::TempDir, MemoEditor, Vec<String>) {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let mut ids = Vec::new();
        for (width, height) in [(12, 32), (32, 12)] {
            let source_path = temp.path().join(format!("{width}.png"));
            image::RgbImage::from_fn(width, height, |x, y| {
                let shade = if x < y { 255 } else { 0 };
                image::Rgb([shade, shade, shade])
            })
            .save(&source_path)
            .unwrap();
            let IngestOutcome::Added { asset } = library
                .ingest_media(IngestMediaRequest {
                    source_path,
                    classification_id: None,
                    source_url: None,
                    collected_at: None,
                    replace_duplicate_metadata: false,
                    source_published_at: None,
                    creator_name: None,
                    creator_handle: None,
                    creator_url: None,
                    import_source: ImportSource::Direct,
                    import_batch_id: uuid::Uuid::new_v4().to_string(),
                })
                .unwrap()
            else {
                panic!("fixture image should be new");
            };
            ids.push(asset.id);
        }
        drop(library);
        let reader = rusqlite::Connection::open_with_flags(
            temp.path().join("library.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let editor = MemoEditor::open(temp.path(), &reader).unwrap();
        (temp, editor, ids)
    }

    #[test]
    fn undo_of_mixed_favorites_preserves_previously_liked_items() {
        let (_temp, editor, ids) = selection();
        editor.manage_assets("like", &ids[..1], "").unwrap();
        let changed = editor.change_album_membership("like", &ids, "").unwrap();
        assert_eq!(changed, ids[1..]);
        editor.manage_assets("unlike", &changed, "").unwrap();
        assert!(editor.0.get_asset(&ids[0]).unwrap().favorite);
        assert!(!editor.0.get_asset(&ids[1]).unwrap().favorite);
    }

    #[test]
    fn multi_select_keeps_album_and_likes_independent_across_trash_restore() {
        let (_temp, editor, ids) = selection();
        let album = editor
            .0
            .create_album(CreateAlbum {
                name: "Art".into(),
                parent_id: None,
            })
            .unwrap();
        let choices = editor.asset_targets("album-add").unwrap();
        let (id, _) = choices.iter().find(|(id, _)| id == &album.id).unwrap();
        editor.manage_assets("album-add", &ids, id).unwrap();
        editor.manage_assets("like", &ids, "").unwrap();
        editor.manage_assets("trash", &ids, "").unwrap();
        assert_eq!(editor.0.list_trash(None, 10).unwrap().total_count, 2);
        editor.manage_assets("restore", &ids, "").unwrap();
        editor.manage_assets("unlike", &ids[..1], "").unwrap();
        editor.manage_assets("album-remove", &ids[1..], id).unwrap();
        assert!(!editor.0.get_asset(&ids[0]).unwrap().favorite);
        assert!(editor.0.get_asset(&ids[1]).unwrap().favorite);
        let contains_album = |asset: &str| {
            editor
                .0
                .get_asset_albums(asset)
                .unwrap()
                .iter()
                .any(|a| a.id == album.id)
        };
        assert!(contains_album(&ids[0]));
        assert!(!contains_album(&ids[1]));
    }

    #[test]
    fn folder_move_replaces_the_entire_selections_previous_folder() {
        let (_temp, editor, ids) = selection();
        let root = editor
            .0
            .create_classification(CreateClassification {
                kind: ClassificationKind::Root,
                name: "Series".into(),
                parent_id: None,
            })
            .unwrap();
        let child = editor
            .0
            .create_classification(CreateClassification {
                kind: ClassificationKind::Work,
                name: "Work".into(),
                parent_id: Some(root.id.clone()),
            })
            .unwrap();
        editor.manage_assets("folder-move", &ids, &root.id).unwrap();
        let choices = editor.asset_targets("folder-move").unwrap();
        let (destination, _) = choices.iter().find(|(id, _)| id == &child.id).unwrap();
        editor
            .manage_assets("folder-move", &ids, destination)
            .unwrap();
        for id in ids {
            let folders = editor.0.get_asset_classifications(&id).unwrap();
            assert_eq!(folders.len(), 1);
            assert_eq!(folders[0].id, child.id);
        }
    }

    #[test]
    fn creator_edits_preserve_post_date_and_reject_stale_inspectors() {
        let (_temp, editor, ids) = selection();
        let id = &ids[0];
        let date = "2026-05-01T10:00:00Z";
        editor
            .0
            .update_asset_metadata(crate::library::models::AssetMetadataPatch {
                asset_id: id.clone(),
                source_published_at: Some(date.into()),
                creator_name: None,
                creator_handle: None,
                creator_url: None,
            })
            .unwrap();
        editor
            .edit_creator(
                id,
                &Default::default(),
                ["New".into(), "".into(), "https://example.org/user".into()],
            )
            .unwrap();
        assert!(editor
            .edit_creator(id, &Default::default(), Default::default())
            .is_err());
        let updated = editor.0.get_asset(id).unwrap();
        assert_eq!(updated.source_published_at.as_deref(), Some(date));
        assert_eq!(updated.creator_name.as_deref(), Some("New"));
    }

    #[test]
    fn folder_reorder_keeps_pins_and_unrelated_entries() {
        let (_temp, editor, _) = selection();
        let parent = editor
            .0
            .create_classification(CreateClassification {
                kind: ClassificationKind::Root,
                name: "Parent".into(),
                parent_id: None,
            })
            .unwrap()
            .id;
        let make = |name: &str| {
            editor
                .0
                .create_classification(CreateClassification {
                    kind: ClassificationKind::Work,
                    name: name.into(),
                    parent_id: Some(parent.clone()),
                })
                .unwrap()
                .id
        };
        let (a, b, c) = (make("A"), make("B"), make("C"));
        editor
            .0
            .save_picker_display(
                vec![parent.clone(), a.clone(), b.clone(), c.clone()],
                vec![b.clone()],
            )
            .unwrap();
        let visible = [a.clone(), c.clone()];
        editor
            .reorder_asset_folders(&c, &a, false, &visible)
            .unwrap();
        assert!(editor
            .reorder_asset_folders(&c, &a, false, &visible)
            .is_err());
        let db = editor.0.connection().unwrap();
        let raw: String = db
            .query_row(
                "SELECT value FROM notes_state WHERE key='pickerDisplay'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let result: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(
            result["classificationOrderIds"],
            serde_json::json!([parent, c, a, b])
        );
        assert_eq!(result["pinnedClassificationIds"], serde_json::json!([b]));
    }
}
