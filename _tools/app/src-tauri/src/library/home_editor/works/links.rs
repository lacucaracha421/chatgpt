use super::{failure, MemoEditor, Reply};
use crate::library::{
    error::LibraryError, models::AssetCollectionPatch, work_artwork::WorkArtworkKind, Library,
};
use serde_json::{json, Value};

impl MemoEditor {
    pub(super) fn pc_work_links(&self, op: &str, id: &str, v: Value) -> Reply {
        let db = &self.0;
        let asset = v["asset"].as_str().unwrap_or_default();
        match op {
            "asset-picker" => {
                let works = db
                    .list_collections()
                    .map_err(failure)?
                    .into_iter()
                    .filter(|w| w.collection_type != crate::library::models::CollectionType::Av)
                    .map(|w| json!({"id":w.id,"title":w.name,"type":w.collection_type}))
                    .collect::<Vec<_>>();
                Ok(
                    json!({"rows":works,"selected":db.get_asset_collections(asset).map_err(failure)?}),
                )
            }
            "links" => db
                .pc_assets_for_work(
                    id,
                    v["query"].as_str().unwrap_or_default(),
                    v["media"].as_str().unwrap_or_default(),
                    v["offset"].as_i64().unwrap_or(0).max(0),
                )
                .map_err(failure),
            "membership" => {
                let patch: AssetCollectionPatch =
                    serde_json::from_value(v).map_err(|_| "연결 정보 확인 필요")?;
                db.patch_asset_collections(patch).map_err(failure)?;
                Ok(Value::Null)
            }
            "cover" => Ok(json!(db
                .set_collection_cover(id, (!asset.is_empty()).then_some(asset))
                .map_err(failure)?)),
            "favorites" | "favorite-change" => {
                use crate::cloud::client::favorite_characters::FavoriteCommand;
                let (client, token) =
                    collection_client(db).map_err(|_| "최애 캐릭터는 서버 연결이 필요합니다.")?;
                if op == "favorite-change" {
                    let mut commands: Vec<FavoriteCommand> =
                        serde_json::from_value(v["commands"].clone())
                            .map_err(|_| "캐릭터 정보 확인 필요")?;
                    if let Some(FavoriteCommand::Create { id, .. }) = commands.first() {
                        let old = id.clone();
                        let new = format!("manual-{}", uuid::Uuid::new_v4());
                        for cmd in &mut commands {
                            match cmd {
                                FavoriteCommand::Create { id, .. }
                                | FavoriteCommand::Update { id, .. }
                                    if *id == old =>
                                {
                                    *id = new.clone()
                                }
                                _ => {}
                            }
                        }
                    }
                    let current = client
                        .favorite_characters(token.expose())
                        .map_err(failure)?;
                    if Some(current.revision) != v["revision"].as_u64() {
                        return Err("최애 캐릭터가 변경되었습니다. 목록을 다시 여십시오.");
                    }
                    return Ok(json!(client
                        .change_favorite_characters(&commands, token.expose())
                        .map_err(failure)?));
                }
                let fav = client
                    .favorite_characters(token.expose())
                    .map_err(failure)?;
                let targets=db.list_character_targets().map_err(|_|"캐릭터 목록 확인 실패")?.into_iter().filter(|t|t.role=="character")
                    .map(|t|json!({"id":t.id,"name":t.display_name,"series":t.series_classification_id,"folder":t.linked_classification_id,"thumbnail":t.thumbnail_asset_id})).collect::<Vec<_>>();
                let folders = db.list_classifications().map_err(failure)?;
                let series = folders
                    .iter()
                    .map(|f| (&f.id, &f.name))
                    .collect::<std::collections::HashMap<_, _>>();
                let works = db
                    .list_collections()
                    .map_err(failure)?
                    .into_iter()
                    .filter(|w| w.collection_type != crate::library::models::CollectionType::Av)
                    .map(|w| json!({"id":w.id,"name":w.name}))
                    .collect::<Vec<_>>();
                let tree = folders
                    .iter()
                    .map(|f| json!({"id":f.id,"parent":f.parent_id,"container":f.is_container}))
                    .collect::<Vec<_>>();
                Ok(
                    json!({"doc":fav,"targets":targets,"series":series,"folders":tree,"works":works}),
                )
            }
            _ => Err("연결 정보 확인 필요"),
        }
    }
    pub fn pc_work_image(&self, id: &str, role: &str, bytes: &[u8]) -> Reply {
        let work = self.0.get_collection(id).map_err(failure)?;
        use crate::library::models::CollectionType::*;
        let kind = match (work.collection_type, role) {
            (Game | Movie | Manga, "cover") => WorkArtworkKind::Cover,
            (Game, "background") => WorkArtworkKind::Hero,
            (Movie, "background") => WorkArtworkKind::Backdrop,
            _ => return Err("지원하지 않는 이미지 종류"),
        };
        let db = &self.0;
        let item = db
            .prepare_work_artwork(id, bytes)
            .map_err(|_| "이미지 형식 또는 크기 확인 필요")?;
        let mut connection = db.connection().map_err(failure)?;
        let tx = connection.transaction().map_err(|_| "저장 시작 실패")?;
        let key = format!("{}/{}", kind.as_str(), item.original.sha256);
        let auth =
            crate::library::collection_authority::collection_write_status(&tx).map_err(failure)?;
        let art = Library::insert_work_artwork_in_transaction(
            &tx,
            id,
            "local-manual",
            &key,
            kind,
            None,
            &item,
        )
        .map_err(failure)?;
        tx.commit().map_err(|_| "저장 실패")?;
        if !auth.active || art == item.id {
            item.commit();
        }
        Ok(Value::Null)
    }
}
impl Library {
    fn pc_assets_for_work(
        &self,
        id: &str,
        query: &str,
        media: &str,
        offset: i64,
    ) -> Result<Value, LibraryError> {
        let db = self.connection()?;
        let mut stmt=db.prepare("SELECT a.id,coalesce(nullif(a.title,''),a.original_name),a.media_kind,
            EXISTS(SELECT 1 FROM collection_assets ca WHERE ca.collection_id=?1 AND ca.asset_id=a.id) AS linked
            FROM assets a WHERE a.status='normal' AND (?3='' OR a.media_kind=?3) AND
            ((?2='' AND a.id IN (SELECT asset_id FROM collection_assets WHERE collection_id=?1))
            OR (?2<>'' AND (instr(lower(a.title),lower(?2)) OR instr(lower(a.original_name),lower(?2)))))
            ORDER BY linked DESC,2 COLLATE NOCASE,a.id LIMIT 49 OFFSET ?4")?;
        let rows=stmt.query_map(rusqlite::params![id,query,media,offset],|r|Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"type":r.get::<_,String>(2)?,"linked":r.get::<_,bool>(3)?})))?.collect::<Result<Vec<_>,_>>()?;
        Ok(json!(rows))
    }
}

fn collection_client(
    library: &crate::library::Library,
) -> Result<
    (
        crate::cloud::client::CloudClient,
        crate::library::credential::CloudCredential,
    ),
    crate::library::error::LibraryError,
> {
    let config = library.cloud_sync_config()?;
    if !config.enabled {
        return Err(crate::library::error::LibraryError::InvalidCloudSyncConfig);
    }
    let endpoint = config
        .api_base_url
        .ok_or(crate::library::error::LibraryError::InvalidCloudSyncConfig)?;
    Ok((
        library.cloud_client(&endpoint)?,
        crate::library::credential::read_cloud_api_token_os()?,
    ))
}
