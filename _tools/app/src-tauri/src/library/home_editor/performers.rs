use super::MemoEditor;
use crate::library::{
    av_link::provider::NetworkClient, av_portrait::AvPortraitState, av_stashdb::AvProfileState,
    performer_provider as provider,
};
use serde_json::{json, Value};

#[derive(Default, Clone)]
pub struct PcPerformerSession {
    portraits: AvPortraitState,
    profiles: AvProfileState,
}

type Result<T> = std::result::Result<T, &'static str>;
const READ: &str = "배우 정보를 불러오지 못했어요.";
const SAVE: &str = "저장하지 못했어요. 최신 정보를 확인해 주세요.";
const ONLINE: &str = "프로필을 가져오지 못했어요. 연결과 StashDB 설정을 확인해 주세요.";

impl MemoEditor {
    pub fn performer_index(&self) -> Result<Value> {
        let credits = self.0.list_av_performer_credits().map_err(|_| READ)?;
        let favorites = self.0.list_av_favorites().map_err(|_| READ)?;
        let db = self.0.connection().map_err(|_| READ)?;
        let mut stmt = db.prepare("SELECT c.id, COALESCE(NULLIF(d.release_date,''),c.release_date,''),a.id
           FROM collections c LEFT JOIN collection_av_details d ON d.collection_id=c.id
           LEFT JOIN collection_work_artworks a ON a.collection_id=c.id AND a.selected=1 AND a.kind='cover'
           WHERE c.type='av'").map_err(|_| READ)?;
        let works = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })
            .map_err(|_| READ)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|_| READ)?;
        Ok(
            json!({"people":credits.people,"credits":credits.credits,"works":works,
            "favorites":favorites.into_iter().map(|f|f.id).collect::<Vec<_>>() }),
        )
    }

    pub fn performer_page(&self, id: &str) -> Result<Value> {
        let mut page = json!(self.0.get_av_performer(id).map_err(|_| READ)?);
        page["state"] = self.0.av_person_profile_state(id).map_err(|_| READ)?;
        page["sources"] = json!(self.0.list_av_portrait_sources(id).map_err(|_| READ)?);
        page["provider"] = json!(self.0.get_av_performer_profile(id).ok().flatten());
        Ok(page)
    }

    pub fn performer_action(
        &self,
        session: &PcPerformerSession,
        id: &str,
        op: &str,
        arg: &str,
        data: Value,
    ) -> Result<Value> {
        let lib = &self.0;
        let profiles = &session.profiles;
        let portraits = &session.portraits;
        match op {
            "favorite" => lib.set_av_favorite(id, arg == "1").map_err(|_| SAVE)?,
            "memo" => {
                lib.save_av_person_memo(id, Some(arg.into()))
                    .map_err(|_| "메모는 2,000자까지 저장할 수 있어요.")?;
            }
            "fields" => {
                lib.set_av_person_profile_fields(
                    id,
                    data["changes"].clone(),
                    data["expected"].clone(),
                )
                .map_err(|_| "입력값이나 다른 기기에서 변경한 정보를 확인해 주세요.")?;
            }
            "resolve" => {
                lib.resolve_av_person_profile_conflict(id, arg, data == true)
                    .map_err(|_| SAVE)?;
            }
            "discard-merge" => {
                let state = lib.av_person_profile_state(id).map_err(|_| READ)?;
                if !state["mergeConflicts"]
                    .as_array()
                    .is_some_and(|items| items.iter().any(|item| item["operationId"] == arg))
                {
                    return Err(SAVE);
                }
                lib.discard_av_people_merge(arg).map_err(|_| SAVE)?;
            }
            "merge-check" => {
                let read = |id: &str| lib.refresh_av_person_profile_state(id).map_err(|_| ONLINE);
                let a = read(id)?;
                let b = read(arg)?;
                if [&a, &b].iter().any(|v| {
                    v["mergeSupported"] != true
                        || v["mergePending"] == true
                        || v["profilePending"] == true
                }) {
                    return Err("앞선 변경을 동기화한 뒤 다시 시도해 주세요.");
                }
                return Ok(json!([a, b]));
            }
            "merge" => {
                let rev = |i: usize| data[i]["entityRevision"].as_i64().ok_or(SAVE);
                if data[0]["personId"] != id || data[1]["personId"] != arg {
                    return Err(SAVE);
                }
                lib.merge_av_people(id, arg, rev(0)?, rev(1)?)
                    .map_err(|_| SAVE)?;
            }
            "crop" => {
                lib.set_av_portrait_crop(id, arg, serde_json::from_value(data).map_err(|_| SAVE)?)
                    .map_err(|_| SAVE)?;
            }
            "remove-photo" => lib.clear_av_portrait(id).map_err(|_| SAVE)?,
            "commons" => {
                return Ok(json!(lib
                    .preview_av_commons_portrait_with(id, portraits, &NetworkClient::new())
                    .map_err(|_| ONLINE)?
                    .ok_or("사용할 수 있는 사진이 없어요.")?))
            }
            "use-commons" => {
                lib.use_av_commons_portrait(id, portraits)
                    .map_err(|_| SAVE)?;
            }
            "photo" => {
                return Ok(json!(provider::preview_av_stashdb_portrait(
                    lib, id, arg, portraits
                )
                .map_err(|_| ONLINE)?))
            }
            "use-photo" => {
                provider::use_av_stashdb_portrait(lib, id, portraits).map_err(|_| SAVE)?;
            }
            "detail" => {
                return Ok(json!(
                    provider::get_av_stashdb_profile_detail(lib, id).map_err(|_| ONLINE)?
                ))
            }
            "find" => {
                return Ok(json!(
                    provider::search_av_performer_profile(lib, id).map_err(|_| ONLINE)?
                ))
            }
            "choose" => {
                provider::choose_av_performer_profile(lib, id, arg, profiles)
                    .map_err(|_| ONLINE)?;
            }
            "refresh" => {
                provider::refresh_av_performer_profile(lib, id, true, profiles)
                    .map_err(|_| ONLINE)?;
            }
            "dismiss" => {
                provider::dismiss_av_performer_profile(lib, id, profiles).map_err(|_| SAVE)?;
            }
            "unlink" => {
                provider::clear_av_performer_profile(lib, id, profiles).map_err(|_| SAVE)?
            }
            _ => return Err(SAVE),
        }
        Ok(Value::Null)
    }
}
