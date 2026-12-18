//! Native series management uses the same desktop lease, domain checks and
//! transaction boundaries as the character commands.
use super::MemoEditor;
use crate::library::{
    character_groups::GroupDraft,
    character_hub::Series,
    character_workflow::{ManualCharacterRequest, SeriesAssetExclusionRequest},
    characters::{CharacterSettingsDraft, Error, Result, Target, TargetDraft},
    Library,
};
use serde::Deserialize;
use serde_json::json;
mod references;

pub(super) fn runtime() -> Result<crate::library::character_worker::RuntimeConfig> {
    let (script, settings) = runtime_paths()?;
    crate::library::character_worker::RuntimeConfig::configured(script, &settings)
        .map_err(|_| Error::Invalid("캐릭터 인식 환경을 먼저 설정해 주세요."))
}

pub(super) fn runtime_paths() -> Result<(std::path::PathBuf, std::path::PathBuf)> {
    use std::path::PathBuf;
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")));
    let settings = base
        .filter(|p| p.is_absolute())
        .ok_or(Error::Invalid("캐릭터 설정 위치를 찾지 못했어요."))?
        .join("com.lakomics.desktop/character-runtime.json");
    let script = std::env::current_exe()?
        .with_file_name("character-runtime")
        .join("scan_worker.py");
    let script = if script.is_file() {
        script
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../character-runtime/scan_worker.py")
    };
    Ok((script, settings))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manual {
    display_name: String,
    asset_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Move {
    destination_id: String,
    token: String,
}

#[derive(Deserialize)]
struct Conversion {
    token: String,
    confirmation: String,
}

fn optional(value: &str) -> Option<&str> {
    (!value.is_empty()).then_some(value)
}

fn selection(value: &str) -> Result<Vec<String>> {
    let ids: Vec<String> = serde_json::from_str(value)?;
    if ids.is_empty() {
        return Err(Error::Invalid("이미지를 선택해 주세요."));
    }
    Ok(ids)
}

impl MemoEditor {
    /// Series and character identifiers refer to the folder and the item
    /// respectively. Move and conversion previews return a summary and a
    /// desktop token, kept by the caller until the user confirms.
    pub fn edit_series(
        &self,
        op: &str,
        series_id: &str,
        target_id: &str,
        value: &str,
    ) -> std::result::Result<String, &'static str> {
        apply(&self.0, op, series_id, target_id, value).map_err(|err| match err {
            Error::Invalid(message) => message,
            Error::Stale | Error::NotFound => "목록이 바뀌었어요. 새로고침 후 다시 선택해 주세요.",
            Error::InvalidMessage(_) if op == "thumbnail" || op.starts_with("reference-") =>
                "다른 캐릭터에 등록된 이미지가 있어요. 인물을 구분할 수 있는 다른 이미지를 선택해 주세요.",
            Error::InvalidMessage(_) if op.starts_with("unregister") =>
                "옮겨 갈 상위 시리즈와 중복된 이름이 있는지 확인해 주세요.",
            Error::Worker(_) if op.starts_with("reference") || op.starts_with("recommend") =>
                "레퍼런스 분석을 완료하지 못했어요. 인식 환경과 원본 파일을 확인해 주세요.",
            Error::Json(_) => "입력한 값과 선택한 항목을 확인해 주세요.",
            _ => "시리즈 작업을 완료하지 못했어요. 다시 시도해 주세요.",
        })
    }
}

fn apply(lib: &Library, op: &str, series: &str, id: &str, value: &str) -> Result<String> {
    let registered = lib
        .character_series()?
        .into_iter()
        .find(|s| s.classification_id == series);
    if op == "register" {
        if registered.is_some() {
            return Err(Error::Stale);
        }
        lib.save_character_series(Series {
            classification_id: series.to_owned(),
            hero_asset_id: None,
            auto_classify: true,
        })?;
        return Ok("시리즈로 등록했어요.".into());
    }
    let mut current = registered.ok_or(Error::Stale)?;
    let status = match op {
        "unregister-preview" | "unregister" => {
            let preview = lib.character_series_unregister_preview(series)?;
            if preview.refusal.is_some() {
                return Err(Error::Invalid(if !preview.collisions.is_empty() {
                    "상위 시리즈에 같은 이름의 캐릭터나 그룹이 있어요. 이름을 먼저 변경해 주세요."
                } else {
                    "옮겨 갈 상위 시리즈가 없어요. 캐릭터와 기타 이미지를 먼저 옮겨 주세요."
                }));
            }
            let mut summary = format!(
                "「{}」의 시리즈 등록을 해제해요. 이미지와 폴더 위치는 유지돼요.",
                preview.series_name
            );
            if let Some(destination) = preview.destination_name {
                summary.push_str(&format!(
                    "\n「{}」로 캐릭터 {}명, 그룹 {}개, 기타 이미지 {}장을 옮겨요.",
                    destination,
                    preview.character_count,
                    preview.group_count,
                    preview.extras_image_count
                ));
            }
            if op == "unregister-preview" {
                return Ok(summary);
            }
            if summary != value {
                return Err(Error::Stale);
            }
            lib.unregister_character_series(series)?;
            "시리즈 등록을 해제했어요."
        }
        "auto-on" | "auto-off" | "hero" => {
            if op == "hero" {
                current.hero_asset_id = optional(value).map(str::to_owned);
            } else {
                current.auto_classify = op == "auto-on";
            }
            lib.save_character_series(current)?;
            "시리즈 설정을 저장했어요."
        }
        "reference-new-preview" | "reference-new" => {
            return references::register(lib, series, id, op, value)
        }
        "create" => {
            lib.save_character_settings_in_group(
                CharacterSettingsDraft {
                    target: TargetDraft {
                        id: None,
                        expected_revision: None,
                        series_classification_id: Some(series.into()),
                        linked_classification_id: None,
                        display_name: value.into(),
                        description: String::new(),
                        thumbnail_asset_id: None,
                        enabled: true,
                    },
                    reference_ids: Vec::new(),
                    reference_regions: Default::default(),
                },
                true,
                optional(id),
            )?;
            "캐릭터를 등록했어요."
        }
        "manual" => {
            let manual: Manual = serde_json::from_str(value)?;
            let request = ManualCharacterRequest {
                series_id: series.into(),
                display_name: manual.display_name,
                asset_ids: manual.asset_ids,
            };
            if id.is_empty() {
                lib.create_manual_character(request)?;
            } else {
                lib.create_manual_character_in_group(request, id)?;
            }
            "선택한 이미지로 캐릭터를 등록했어요."
        }
        "include" | "exclude" => {
            lib.set_character_series_asset_excluded(SeriesAssetExclusionRequest {
                series_id: series.into(),
                asset_ids: selection(value)?,
                excluded: op == "exclude",
            })?;
            "캐릭터 분류 범위를 변경했어요."
        }
        "extras" => {
            lib.ensure_character_extras(series, optional(id))?;
            "기타를 추가했어요."
        }
        "group-order" => {
            lib.reorder_character_groups(series, &serde_json::from_str::<Vec<String>>(value)?)?;
            "그룹 순서를 저장했어요."
        }
        "character-order" => {
            lib.reorder_character_folders(
                series,
                optional(id),
                &serde_json::from_str::<Vec<String>>(value)?,
            )?;
            "캐릭터 순서를 저장했어요."
        }
        "group-create" | "group-delete" | "group-rename" | "group-add" | "group-remove" => {
            change_group(lib, op, series, id, value)?;
            "그룹 변경 사항을 저장했어요."
        }
        _ => {
            let target = lib.get_character_target(id)?;
            if target.series_classification_id.as_deref() != Some(series) || target.is_extras() {
                return Err(Error::Stale);
            }
            return change_character(lib, op, target, value);
        }
    };
    Ok(status.into())
}

fn change_group(lib: &Library, op: &str, series: &str, id: &str, value: &str) -> Result<()> {
    if op == "group-create" {
        if id.is_empty() {
            lib.create_character_extras_group(series, value)?;
            return Ok(());
        }
        return lib.save_character_group(GroupDraft {
            id: None,
            series_id: series.into(),
            expected_revision: None,
            name: value.into(),
            target_ids: vec![id.into()],
            delete: false,
        });
    }
    let group_id = if matches!(op, "group-add" | "group-remove") {
        value
    } else {
        id
    };
    let mut group = lib
        .character_groups(series)?
        .into_iter()
        .find(|g| g.id == group_id)
        .ok_or(Error::Stale)?;
    match op {
        "group-rename" => {
            // The domain treats a save with zero real members as dissolving
            // the group. Do not send such a draft from a rename action.
            if group.target_ids.is_empty() {
                return Err(Error::Invalid(
                    "캐릭터를 추가한 뒤 그룹 이름을 변경해 주세요.",
                ));
            }
            group.name = value.into();
        }
        "group-add" if !group.target_ids.iter().any(|target| target == id) => {
            group.target_ids.push(id.into())
        }
        "group-remove" if group.target_ids.iter().any(|target| target == id) => {
            group.target_ids.retain(|target| target != id)
        }
        "group-delete" => (),
        _ => return Err(Error::Stale),
    }
    lib.save_character_group(GroupDraft {
        id: Some(group.id),
        series_id: group.series_id,
        expected_revision: Some(group.revision),
        name: group.name,
        target_ids: group.target_ids,
        delete: op == "group-delete",
    })
}

fn change_character(lib: &Library, op: &str, target: Target, value: &str) -> Result<String> {
    let status = match op {
        "move-preview" => {
            let preview = lib.character_series_move_preview(&target.id, value)?;
            let mut summary = format!("연결된 파일 {}개 중 {}개를 이동해요. 공유 연결 {}개와 레퍼런스, 지정 이력은 유지돼요.",
                preview.asset_count, preview.relocation_count, preview.shared_count);
            if !preview.shared_locations.is_empty() {
                summary.push_str("\n공유 파일은 공통 상위 폴더에 보관해요.");
            }
            if let Some(group) = preview.group_name {
                summary.push_str(&format!(
                    "\n「{group}」에서 제외돼요. 빈 그룹은 자동 해제돼요."
                ));
            }
            return Ok(json!({"summary": summary, "token": preview.token}).to_string());
        }
        "move" => {
            let request: Move = serde_json::from_str(value)?;
            lib.move_character_to_series(&target.id, &request.destination_id, &request.token)?;
            "캐릭터를 이동했어요."
        }
        "convert-preview" => {
            let preview = lib.character_conversion_preview(&target.id)?;
            let destination = if preview.destination_id.is_some() {
                "같은 이름의 폴더에 합쳐요."
            } else {
                "같은 이름의 폴더를 만들어요."
            };
            let summary = format!("「{}」의 이미지와 레퍼런스 {}개를 옮겨요. {destination}\n캐릭터 등록과 판단 이력은 삭제돼요. 공유 연결 {}개는 유지되고 누락·휴지통 {}개는 복원하지 않아요.",
                preview.name, preview.asset_count, preview.shared_count, preview.unavailable_count);
            return Ok(json!({"summary": summary, "token": preview.token}).to_string());
        }
        "convert" => {
            let request: Conversion = serde_json::from_str(value)?;
            lib.convert_character_to_folder(&target.id, &request.token, &request.confirmation)?;
            "일반 폴더로 전환했어요."
        }
        "reference-preview"
        | "reference-add-preview"
        | "reference-bind"
        | "recommend-preview"
        | "recommend"
        | "reinforce-undo"
        | "reinforce-ack" => {
            return references::perform(lib, op, target, value);
        }
        "reference-add" | "reference-remove" => {
            let selected = selection(value)?;
            let mut ids: Vec<_> = target
                .usable_references()
                .filter_map(|reference| reference.asset_id.clone())
                .collect();
            if op == "reference-add" {
                for asset_id in selected {
                    if !ids.contains(&asset_id) {
                        ids.push(asset_id);
                    }
                }
            } else {
                if selected.iter().any(|asset_id| !ids.contains(asset_id)) {
                    return Err(Error::Stale);
                }
                ids.retain(|asset_id| !selected.contains(asset_id));
            }
            lib.replace_character_references_selection(&target.id, target.revision, &ids, true)?;
            "레퍼런스를 저장했어요."
        }
        "rename" | "description" | "thumbnail" | "enable" | "disable" => {
            let mut draft = TargetDraft {
                id: Some(target.id),
                expected_revision: Some(target.revision),
                series_classification_id: target.series_classification_id,
                linked_classification_id: target.linked_classification_id,
                display_name: target.display_name,
                description: target.description,
                thumbnail_asset_id: target.thumbnail_asset_id,
                enabled: target.enabled,
            };
            match op {
                "rename" => draft.display_name = value.into(),
                "description" => draft.description = value.into(),
                "thumbnail" => draft.thumbnail_asset_id = optional(value).map(str::to_owned),
                _ => draft.enabled = op == "enable",
            }
            lib.save_character_target_selection(draft, true)?;
            "캐릭터 설정을 저장했어요."
        }
        _ => return Err(Error::Invalid("지원하지 않는 캐릭터 작업이에요.")),
    };
    Ok(status.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::models::{ClassificationKind, CreateClassification};

    #[test]
    fn unregister_requires_the_previewed_set_of_characters() {
        let dir = tempfile::tempdir().unwrap();
        let editor = MemoEditor(Library::open(dir.path()).unwrap());
        let root = editor
            .0
            .create_classification(CreateClassification {
                kind: ClassificationKind::Root,
                name: "Root".into(),
                parent_id: None,
            })
            .unwrap();
        let child = editor
            .0
            .create_classification(CreateClassification {
                kind: ClassificationKind::Work,
                name: "Series".into(),
                parent_id: Some(root.id.clone()),
            })
            .unwrap();
        editor.edit_series("register", &root.id, "", "").unwrap();
        let action = |op: &str, value: &str| editor.edit_series(op, &child.id, "", value);
        action("register", "").unwrap();
        let old = action("unregister-preview", "").unwrap();
        action("create", "First").unwrap();
        assert!(action("unregister", &old).is_err());
        let targets = editor.0.list_character_targets().unwrap();
        let first = targets.iter().find(|t| t.display_name == "First").unwrap();
        assert!(first.manual_only);
        assert_eq!(
            first.series_classification_id.as_deref(),
            Some(child.id.as_str())
        );
        action("unregister", &action("unregister-preview", "").unwrap()).unwrap();
        let moved = editor.0.get_character_target(&first.id).unwrap();
        assert_eq!(moved.series_classification_id, Some(root.id));
    }
}
