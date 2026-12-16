//! Folder conversions use the same registration snapshot, group token and
//! whole-container rehearsal as the desktop commands.
use super::MemoEditor;
use crate::library::{
    character_containers::{ContainerMove, RegistrationMode, RegistrationPreviewRequest},
    characters::{Error, FolderRegistration, Result},
    Library,
};
use serde_json::{json, Value};

fn structure(lib: &Library, id: &str, name: &str, op: &str, data: Value) -> Result<Value> {
    let db = lib.connection()?;
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM classification_entries WHERE id=?1 AND name=?2)",
        [id, name],
        |r| r.get::<_, bool>(0),
    )? || crate::library::classification::classification_in_role_scope(&db, id, "originals")?
    {
        return Err(Error::Stale);
    }
    // Each conversion command takes its own database lock.
    drop(db);
    match op {
        "organize-group" => Ok(json!(lib.character_folder_group_preview(id)?)),
        "apply-group" => Ok(json!(
            lib.tidy_character_folder_into_group(id, data.as_str().ok_or(Error::Stale)?)?
        )),
        "preview-moves" | "apply-moves" => {
            let moves: Vec<ContainerMove> = serde_json::from_value(data["moves"].clone())?;
            let preview = json!(lib.container_conversion_preview(id, &moves)?);
            if op == "preview-moves" {
                return Ok(preview);
            }
            if preview != data["summary"] {
                return Err(Error::Stale);
            }
            Ok(json!(lib.convert_to_container(id, &moves)?))
        }
        "apply-character" => {
            let request: FolderRegistration = serde_json::from_value(data)?;
            if request.folder_id != id {
                return Err(Error::Stale);
            }
            lib.character_registration_preview(RegistrationPreviewRequest {
                series_id: request.series_id.clone(),
                mode: RegistrationMode::Folder,
                reference_ids: vec![],
            })?;
            let saved = lib.register_character_folder(request)?;
            Ok(
                json!({"seriesId":saved.target.series_classification_id,"id":saved.target.id,"recommend":saved.reference_candidate_count>0}),
            )
        }
        "make-character" | "container" => {
            let entries = lib.list_classifications()?;
            let folder = entries.iter().find(|f| f.id == id).ok_or(Error::Stale)?;
            let occupied = op == "container";
            let registered = lib.character_series()?;
            if folder.is_container
                || occupied != folder.parent_id.is_none()
                || (!occupied && registered.iter().any(|s| s.classification_id == id))
            {
                return Err(Error::Stale);
            }
            let mut destinations = Vec::new();
            let mut parent = None;
            if occupied {
                parent = Some(folder);
            } else {
                let mut current = Some(folder);
                while let Some(row) = current {
                    if row.is_container {
                        parent = Some(row);
                        break;
                    }
                    destinations.push(json!({"id":row.id,"name":row.name}));
                    current = entries
                        .iter()
                        .find(|p| Some(&p.id) == row.parent_id.as_ref());
                }
            }
            if let Some(top) = parent {
                let mut children = entries
                    .iter()
                    .filter(|e| {
                        e.parent_id.as_ref() == Some(&top.id)
                            && !e.is_container
                            && registered.iter().any(|s| s.classification_id == e.id)
                    })
                    .collect::<Vec<_>>();
                children.sort_by_key(|c| (std::cmp::Reverse(c.total_asset_count), &c.name));
                destinations.extend(
                    children
                        .into_iter()
                        .map(|c| json!({"id":c.id,"name":c.name,"child":true})),
                );
            }
            let mut targets = Vec::new();
            for t in lib.list_character_targets()? {
                if t.is_extras() {
                    continue;
                }
                let Some(series) = t.series_classification_id.as_deref() else {
                    continue;
                };
                if if occupied {
                    series == id
                } else {
                    t.enabled && destinations.iter().any(|d| d["id"] == series)
                } {
                    targets.push(json!({"series":series,"id":t.id,"name":t.display_name,"fingerprint":t.fingerprint}));
                }
            }
            let mut out = json!({"destinations":destinations,"targets":targets,
                "parent":parent.map(|p|json!({"id":p.id,"name":p.name}))});
            if !occupied {
                let recursive = data["recursive"] == true;
                out["snapshot"] = json!(lib.character_folder_asset_snapshot(id.into(), recursive)?);
                let db = lib.connection()?;
                let images=db.prepare("WITH RECURSIVE scope(id) AS (
                    SELECT ?1 UNION SELECT e.id FROM classification_entries e JOIN scope p ON e.parent_id=p.id WHERE ?2)
                    SELECT DISTINCT a.id FROM scope p JOIN asset_classifications ac ON ac.classification_id=p.id
                    JOIN assets a ON a.id=ac.asset_id WHERE a.status='normal' AND a.media_kind='image'
                    ORDER BY a.collected_at DESC,a.id")?.query_map(rusqlite::params![id,recursive],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
                out["photos"] = json!(images);
            }
            Ok(out)
        }
        _ => Err(Error::Stale),
    }
}

impl MemoEditor {
    pub fn folder_conversion(
        &self,
        id: &str,
        name: &str,
        op: &str,
        data: Value,
    ) -> std::result::Result<Value, &'static str> {
        structure(&self.0, id, name, op, data).map_err(|e| match e {
            Error::Invalid(reason) => reason,
            Error::Stale | Error::NotFound => {
                "폴더나 캐릭터가 바뀌었어요. 미리보기를 다시 확인해 주세요."
            }
            _ => "폴더 전환에 실패했어요. 대상과 시리즈를 다시 확인해 주세요.",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::characters::tests::Fixture;

    #[test]
    fn preview_and_transfer_a_folder_character_to_a_child_series() {
        let f = Fixture::new();
        let editor = MemoEditor(f.library.clone());
        let target = editor
            .character_action(
                "create",
                &json!({
                    "seriesId":f.outside,"displayName":"Artist","assetIds":["asset-6"]
                }),
            )
            .unwrap();
        let dest = editor
            .create_child_series(&f.outside, "Other", "Chapter")
            .unwrap();
        let command = |op, data| {
            editor
                .folder_conversion(&f.outside, "Other", op, data)
                .unwrap()
        };
        let options = command("container", Value::Null);
        assert_eq!(options["targets"][0]["id"], target["id"]);
        let mut data = json!({"moves":[{"targetId":target["id"],"destinationId":dest}]});
        data["summary"] = command("preview-moves", data.clone());
        command("apply-moves", data);
        let moved = f
            .library
            .get_character_target(target["id"].as_str().unwrap())
            .unwrap();
        assert_eq!(moved.series_classification_id, Some(dest));
    }
}
