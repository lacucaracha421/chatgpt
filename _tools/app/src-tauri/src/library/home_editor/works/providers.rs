use super::{failure, MemoEditor, Reply};
use crate::library::{credential as vault, error::LibraryError};
use serde_json::{json, Value};

const INPUT: &str = "선택한 작품과 연결 정보 확인 필요";
const KEY: &str = "API 설정에서 인증 정보 확인 필요";

fn credentials(op: &str, p: &str, v: &Value) -> Result<Value, LibraryError> {
    let secret = v["secret"].as_str().unwrap_or_default();
    match (op, p) {
        ("key-save", "igdb") => {
            vault::set_igdb_credentials_os(v["client"].as_str().unwrap_or_default(), secret)?;
        }
        ("key-save", "tmdb") => {
            vault::set_tmdb_token_os(secret)?;
        }
        ("key-save", "kakao") => vault::set_kakao_key(secret)?,
        ("key-save", "stashdb") => {
            vault::set_stashdb_credentials_os(secret)?;
        }
        ("key-delete", "igdb") => {
            vault::delete_igdb_credentials_os()?;
        }
        ("key-delete", "tmdb") => {
            vault::delete_tmdb_token_os()?;
        }
        ("key-delete", "kakao") => vault::delete_kakao_key()?,
        ("key-delete", "stashdb") => {
            vault::delete_stashdb_credentials_os()?;
        }
        ("keys", _) => {
            return Ok(json!({
                "kakao":vault::kakao_key_status().ok(),
                "igdb":vault::igdb_credential_status().ok().map(|s|s.configured),
                "tmdb":vault::tmdb_credential_status().ok().map(|s|s.configured),
                "stashdb":vault::stashdb_credential_status().ok().map(|s|s.configured),
            }))
        }
        _ => return Err(LibraryError::InvalidExternalBinding),
    }
    Ok(Value::Null)
}
impl MemoEditor {
    pub(super) fn pc_provider(&self, op: &str, id: &str, v: Value) -> Reply {
        let db = &self.0;
        let p = v["provider"].as_str().unwrap_or_default();
        let q = v["query"].as_str().unwrap_or_default();
        let media = v["mediaType"].as_str();
        let number = || v["external"].as_i64().ok_or(INPUT);
        let key = || vault::read_kakao_key().map_err(|_| KEY);
        macro_rules! output {
            ($e:expr) => {
                Ok(json!($e.map_err(failure)?))
            };
        }
        macro_rules! request {
            () => {
                serde_json::from_value(v["request"].clone()).map_err(|_| INPUT)?
            };
        }
        match (op, p) {
            ("keys" | "key-save" | "key-delete", _) => {
                credentials(op, p, &v).map_err(|_| "인증 정보와 Windows 자격 증명 저장소 확인 필요")
            }
            ("connections", _) if id.is_empty() => Ok(json!({})),
            ("connections", _) => match v["type"].as_str() {
                Some("manga") => Ok(
                    json!({"mangadex":db.get_mangadex_connection(id).map_err(failure)?,
                    "kakao":db.get_kakao_connection(id).map_err(failure)?}),
                ),
                Some("game") => Ok(json!({"igdb":db.get_igdb_connection(id).map_err(failure)?})),
                Some("movie") => Ok(json!({"tmdb":db.get_tmdb_connection(id).map_err(failure)?})),
                _ => Err(INPUT),
            },
            ("search", "mangadex") => {
                output!(db.search_mangadex_routed(q, (!id.is_empty()).then_some(id)))
            }
            ("preview", "mangadex") => {
                output!(db.preview_mangadex(v["external"].as_str().ok_or(INPUT)?))
            }
            ("apply", "mangadex") => output!(db.apply_mangadex_routed(request!())),
            ("refresh", "mangadex") => output!(db.refresh_mangadex(id)),
            ("volumes", "mangadex") => output!(db.sync_mangadex_volume_covers(id)),
            ("search", "kakao") => {
                if db.server_kakao_binds_enabled().map_err(failure)? {
                    output!(db.search_server_kakao(q))
                } else {
                    output!(db.search_kakao(&key()?, q))
                }
            }
            ("apply", "kakao") => output!(db.apply_kakao_routed(request!())),
            ("refresh", "kakao") => {
                if db.server_kakao_binds_enabled().map_err(failure)?
                    && db.server_release_checks_enabled("kakao")
                {
                    output!(db.refresh_server_kakao(id))
                } else {
                    output!(db.refresh_kakao(&key()?, id))
                }
            }
            ("search", "igdb") => output!(db.search_igdb_games(q)),
            ("preview", "igdb") => output!(db.preview_igdb_game(number()?)),
            ("apply", "igdb") if id.is_empty() => output!(db.apply_igdb_game(request!())),
            ("apply", "igdb") => output!(db.connect_igdb_game(id, number()?)),
            ("artwork", "igdb") => output!(db.replace_igdb_game_artwork(request!())),
            ("refresh", "igdb") => output!(db.refresh_igdb_game(id)),
            ("search", "tmdb") => output!(db.search_tmdb_titles(q, media)),
            ("preview", "tmdb") => output!(db.preview_tmdb_title(number()?, media)),
            ("apply", "tmdb") => output!(db.apply_tmdb_movie(request!())),
            ("artwork", "tmdb") => output!(db.replace_tmdb_movie_artwork(request!())),
            ("refresh", "tmdb") => output!(db.refresh_tmdb_movie(id)),
            _ => Err(INPUT),
        }
    }
}
