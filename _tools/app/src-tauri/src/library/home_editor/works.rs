//! Native collection editor. Keep all writes on the same authority-aware paths as Tauri.
use super::MemoEditor;
use crate::library::{
    error::LibraryError,
    models::{CreateCollection, UpdateCollection},
};
use serde_json::{json, Value};

mod av;
mod books;
mod kakao;
mod links;
mod portraits;
mod providers;

type Reply = Result<Value, &'static str>;
fn failure(e: LibraryError) -> &'static str {
    use LibraryError::*;
    match e {
        InvalidMangaDexQuery => "MangaDex 검색어는 두 글자 이상 입력하십시오.",
        InvalidMangaDexIdentity | InvalidMangaDexResponse => "MangaDex 작품 정보 확인 실패",
        MangaDexUnavailable | MangaDexTimedOut => "MangaDex 연결 실패 · 잠시 후 다시 시도하십시오.",
        MangaDexRateLimited => "MangaDex 요청 한도 도달 · 잠시 후 다시 시도하십시오.",
        MangaDexNotFound => "MangaDex에서 작품을 찾을 수 없습니다.",
        DuplicateProviderBinding => "이미 연결된 작품입니다.",
        IgdbCredentialNotConfigured
        | TmdbCredentialNotConfigured
        | AladinCredentialNotConfigured
        | IgdbUnauthorized
        | TmdbUnauthorized => "API 설정에서 인증 정보 확인 필요",
        IgdbRateLimited | TmdbRateLimited => "요청 한도 도달 · 잠시 후 다시 시도하십시오.",
        CollectionAuthorityOperationUnavailable => "현재 서버에서 지원하지 않는 작업입니다.",
        InvalidPersonalRating => "별점은 0~5점 사이에서 0.5점 단위로 입력하십시오.",
        InvalidCollectionReleaseDate => "날짜 형식 확인 필요 · YYYY-MM-DD",
        InvalidMovieRuntime => "상영 시간은 1분 이상이어야 합니다.",
        CollectionDescriptionTooLong => "메모는 2,000자까지 입력할 수 있습니다.",
        DuplicateCollectionName | CollectionNameInTrash => {
            "같은 이름의 작품이 있습니다. 휴지통도 확인하십시오."
        }
        CollectionNotFound => "작품을 찾을 수 없습니다.",
        CollectionNameTooLong => "작품 이름이 너무 깁니다.",
        CloudObjectKeyConflict => "다른 변경과 충돌했습니다. 다시 열어 확인하십시오.",
        _ => "처리 실패 · 연결 상태와 동기화 설정 확인 필요",
    }
}

impl MemoEditor {
    pub fn pc_work(&self, op: &str, id: &str, input: Value) -> Reply {
        let db = &self.0;
        match op {
            "open" | "reopen" => Ok(json!(db.get_collection(id).map_err(failure)?)),
            "trash" => {
                let name = input["name"].as_str().ok_or("작품명 확인 필요")?;
                db.delete_collection_checked(id, Some(name)).map_err(|e| {
                    if matches!(e, LibraryError::CollectionAuthorityOperationUnavailable) {
                        "컬렉션 동기화가 활성화된 라이브러리에서만 휴지통을 사용할 수 있습니다."
                    } else {
                        failure(e)
                    }
                })?;
                Ok(Value::Null)
            }
            "create" => {
                let request: CreateCollection =
                    serde_json::from_value(input).map_err(|_| "작품 정보 확인 필요")?;
                Ok(json!(db.create_collection(request).map_err(failure)?))
            }
            "save" => {
                let mut work = json!(db.get_collection(id).map_err(failure)?);
                let base = &input["base"];
                if base["id"] != id || base["type"] != work["type"] {
                    return Err("작품 정보 변경됨 · 다시 열기 필요");
                }
                for key in [
                    "name",
                    "description",
                    "year",
                    "originalTitle",
                    "runtimeMinutes",
                    "author",
                    "director",
                    "developer",
                    "publisher",
                    "platforms",
                    "productionCompany",
                    "releaseDate",
                    "myScore",
                ] {
                    if let Some(next) = input["changes"].get(key) {
                        if work[key] != base[key] && work[key] != *next {
                            return Err(
                                "다른 기기에서 같은 항목이 변경되었습니다. 다시 열어 확인하십시오.",
                            );
                        }
                        work[key] = next.clone();
                    }
                }
                work["personalBase"] =
                    json!({"myScore":base["myScore"],"description":base["description"]});
                for key in ["myScore", "description"] {
                    if input["changes"].get(key).is_none() {
                        work[key] = base[key].clone();
                    }
                }
                let request: UpdateCollection =
                    serde_json::from_value(work).map_err(|_| "작품 정보 확인 필요")?;
                Ok(json!(db.update_collection(id, request).map_err(failure)?))
            }
            "favorite-files" => self.pc_favorite_files(input),
            "record" => Ok(json!(db.collection_work_record(id).map_err(failure)?)),
            "set-record" => {
                use crate::library::collection_pc::WorkRecordEdit;
                // Keep the existing field-scoped replica write and status validation.
                let edit: WorkRecordEdit =
                    serde_json::from_value(input).map_err(|_| "기록 항목 확인 필요")?;
                if !matches!(
                    edit,
                    WorkRecordEdit::Status { .. } | WorkRecordEdit::OwnedPlatform { .. }
                ) {
                    return Err("기록 항목 확인 필요");
                }
                Ok(json!(db
                    .save_collection_work_record(id, edit)
                    .map_err(failure)?))
            }
            "showcase" => Ok(json!(db
                .set_collection_showcase(id, input.as_bool().ok_or("전시 상태 확인 필요")?)
                .map_err(failure)?)),
            "av-details" | "av-details-save" => self.pc_av_details(id, op, input),
            "av-art" | "av-art-save" => self.pc_av_artwork(id, op, input),
            "av-inbox" | "av-change" | "av-candidate" | "av-works" | "av-target" | "av-apply"
            | "av-people" => self.pc_av_inbox(op, input),
            "review-list" | "review-change" => self.pc_kakao_review(op, id, input),
            "books" | "book-count" | "book-watch" | "book-range" | "book-review"
            | "book-import" => self.pc_books(op, id, &input),
            "import-art" => Ok(json!(db
                .import_local_collection_artworks(id)
                .map_err(failure)?)),
            "links" | "membership" | "cover" | "favorites" | "favorite-change" | "asset-picker" => {
                self.pc_work_links(op, id, input)
            }
            _ => self.pc_provider(op, id, input),
        }
    }
}

#[cfg(test)]
#[test]
fn native_work_trash_requires_sync_and_the_confirmed_name() {
    use crate::library::collection_authority::tests::{adopt, fixture, work};

    let (_dir, library, _) = fixture();
    let editor = MemoEditor(library);
    let draft = editor
        .pc_work("create", "", json!({"type":"game","name":"Offline"}))
        .unwrap();
    let id = draft["id"].as_str().unwrap();
    assert!(editor
        .pc_work("trash", id, json!({"name":"Offline"}))
        .is_err());
    assert!(editor.0.get_collection(id).is_ok());

    let (_dir, library, status) = fixture();
    adopt(&library, &status, json!({"works":[work("w", 1)]}));
    let editor = MemoEditor(library);
    assert!(editor.pc_work("trash", "w", json!({"name":"Old"})).is_err());
    editor
        .pc_work("trash", "w", json!({"name":"Work w"}))
        .unwrap();
    assert!(editor.0.get_collection("w").is_err());
    let db = editor.0.connection().unwrap();
    let queued: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM collection_authority_trash t
         JOIN collection_authority_outbox o ON o.entity_key=t.work_id
         WHERE t.work_id='w' AND o.command_type='deleteWork' AND o.state='pending')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(queued);
}
