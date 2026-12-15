//! The native asset picker and mutations share Home's exclusive desktop lease.
//! Use the same transactions and pending authority intents as desktop commands.
use super::MemoEditor;
use crate::library::{
    artists::{ArtistListQuery, ArtistSummary},
    characters::{self, CharacterMoveTarget},
    error::LibraryError,
    models::{AssetAlbumPatch, AssetClassificationPatch, SetAssetClassification},
};
use std::collections::HashMap;

type Targets = Vec<(String, String)>;
const READ_ERROR: &str = "목록을 불러오지 못했어요. 다시 시도해 주세요.";
const STALE: &str = "선택한 항목이 바뀌었어요. 새로고침 후 다시 선택해 주세요.";
const UNSUPPORTED: &str = "지원하지 않는 에셋 작업이에요.";

fn edit_error(error: LibraryError) -> &'static str {
    match error {
        LibraryError::AssetNotFound
        | LibraryError::ArtistNotFound
        | LibraryError::AlbumNotFound
        | LibraryError::ClassificationNotFound => STALE,
        LibraryError::LikesAlbumAmbiguous => {
            "좋아요 앨범이 여러 개예요. 앨범 이름을 확인해 주세요."
        }
        LibraryError::InvalidArtist(_) => "작가 이름을 확인해 주세요.",
        LibraryError::InvalidAssetSelection => "선택한 에셋에 이 작업을 적용할 수 없어요.",
        _ => "변경 사항을 저장하지 못했어요. 다시 시도해 주세요.",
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

    /// Called only on an explicit user action. Each command receives the whole
    /// selection so a rejected item aborts the batch in the desktop transaction.
    pub fn manage_assets(
        &self,
        op: &str,
        ids: &[String],
        target: &str,
    ) -> Result<(), &'static str> {
        if ids.is_empty() {
            return Err("에셋을 선택해 주세요.");
        }
        match op {
            "album-add" | "album-remove" | "like" | "unlike" => {
                let album = if matches!(op, "like" | "unlike") {
                    self.0.ensure_likes_album().map_err(edit_error)?.id
                } else {
                    target.to_owned()
                };
                let add = matches!(op, "album-add" | "like");
                self.0.patch_asset_albums(AssetAlbumPatch {
                    asset_ids: ids.to_vec(),
                    add_album_ids: if add { vec![album.clone()] } else { vec![] },
                    remove_album_ids: if add { vec![] } else { vec![album] },
                })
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
                            "캐릭터를 지정하지 못했어요. 선택한 에셋과 시리즈 폴더를 확인해 주세요."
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
}
