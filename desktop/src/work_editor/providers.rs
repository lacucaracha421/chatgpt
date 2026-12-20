use super::*;
pub(super) mod setup;
use std::collections::BTreeSet;

#[derive(Clone, Default)]
pub(super) struct Providers {
    connections: Value,
    name: String,
    media: String,
    query: String,
    results: Value,
    groups: BTreeSet<usize>,
    preview: Value,
    pub(super) replace: bool,
    art: [String; 2],
    slot: usize,
    offset: usize,
    message: String,
}
fn label(p: &str) -> &str {
    match p {
        "mangadex" => "MangaDex",
        "kakao" => "카카오 도서",
        "igdb" => "IGDB",
        "tmdb" => "TMDB",
        _ => "StashDB",
    }
}
fn summary(v: &Value) -> String {
    [
        "author",
        "publisher",
        "year",
        "developer",
        "releaseDate",
        "originalTitle",
        "director",
        "productionCompany",
        "japaneseTitle",
        "status",
    ]
    .iter()
    .map(|k| display(&v[k]))
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("  ·  ")
}
fn external(v: &Value) -> Value {
    for key in ["movieId", "gameId", "mangaId"] {
        if !v[key].is_null() {
            return v[key].clone();
        }
    }
    Value::Null
}
fn decision(id: &str) -> Value {
    match id {
        "" => json!({"kind":"keep"}),
        "-" => json!({"kind":"clear"}),
        _ => json!({"kind":"select","filePath":id,"imageId":id}),
    }
}
impl Providers {
    pub(super) fn search(&self, ui: &WorkEdit) {
        let mut rows = vec![field("query", "검색어", &json!(self.query), "작품명")];
        if self.name == "tmdb" {
            rows.push(row(
                "switch",
                if self.media == "tv" {
                    "시리즈"
                } else {
                    "영화"
                },
                "클릭하여 영화·시리즈 전환",
            ));
        }
        for (i, v) in list(&self.results).iter().enumerate() {
            let mut title = text(&v["title"]).to_string();
            if self.name == "tmdb" {
                title.push_str(
                    if v["mediaType"] == "tv" || (v["mediaType"].is_null() && self.media == "tv") {
                        "   ·   시리즈"
                    } else {
                        "   ·   영화"
                    },
                );
            }
            if self.name == "kakao" {
                let vols = list(&v["volumes"]);
                title.push_str(&format!("   ·   {}권", vols.len()));
            }
            rows.push(WorkEntry {
                marked: self.groups.contains(&i),
                ..row(&format!("hit:{i}"), &title, &summary(v))
            });
        }
        show(
            ui,
            "search",
            &format!("{}   /   작품 검색", label(&self.name)),
            if self.groups.is_empty() {
                "검색"
            } else {
                if ui.get_registering() {
                    "선택 적용"
                } else {
                    "선택한 시리즈 연결"
                }
            },
            rows,
        );
        if self.results == json!([]) {
            ui.set_notice("검색 결과 없음".into());
        } else if self.name == "kakao" && self.results.is_array() {
            ui.set_notice(
                format!(
                    "시리즈 {}개 선택 · 같은 작품의 시리즈만 함께 선택하십시오.",
                    self.groups.len()
                )
                .into(),
            );
        }
    }
    pub(super) fn preview(&self, ui: &WorkEdit, new: bool) {
        let v = &self.preview;
        let mut rows = vec![row("", text(&v["proposedTitle"]), &summary(v))];
        if !text(&v["overview"]).is_empty() {
            rows.push(row("", "소개", text(&v["overview"])));
        }
        if self.name == "tmdb" || self.name == "igdb" && (new || self.replace) {
            for (i, name) in ["표지", "배경"].iter().enumerate() {
                let selected = match self.art[i].as_str() {
                    "" if self.replace => "기존 이미지 유지",
                    "" | "-" => "선택 안 함",
                    _ => "선택됨",
                };
                rows.push(row(
                    &format!("slot:{i}"),
                    name,
                    if self.art[i] == "-" && self.replace {
                        "이미지 해제"
                    } else {
                        selected
                    },
                ));
            }
        }
        if new {
            rows.push(row("repick", "다른 작품 선택", "검색 결과로 돌아가기"));
        }
        let reconnect = !self.connections[&self.name].is_null();
        show(
            ui,
            "preview",
            &format!("{}   /   미리보기", label(&self.name)),
            if self.replace {
                "이미지 저장"
            } else if new {
                "선택 적용"
            } else if reconnect {
                "다시 연결"
            } else {
                "작품 연결"
            },
            rows,
        );
        if reconnect && !self.replace {
            ui.set_notice("선택한 작품으로 기존 연결을 교체합니다.".into());
        }
    }
    fn candidates(&self) -> Vec<&Value> {
        let fields: &[&str] = match (self.name.as_str(), self.slot) {
            ("igdb", 0) => &["covers"],
            ("igdb", _) => &["artworks", "screenshots"],
            (_, 0) => &["posters"],
            _ => &["backdrops"],
        };
        fields.iter().flat_map(|k| list(&self.preview[k])).collect()
    }
    fn art(&self, ui: &WorkEdit) {
        let mut rows = vec![];
        if self.replace {
            rows.push(row("keep", "기존 이미지 유지", ""));
        }
        rows.push(row(
            "none",
            if self.replace {
                "이미지 해제"
            } else {
                "선택 안 함"
            },
            "",
        ));
        let choices = self.candidates();
        if self.offset > 0 {
            rows.push(row("prev", "이전 이미지", ""));
        }
        for (i, v) in choices.iter().enumerate().skip(self.offset).take(6) {
            let key = text(
                &v[if self.name == "igdb" {
                    "imageId"
                } else {
                    "filePath"
                }],
            );
            rows.push(WorkEntry {
                marked: self.art[self.slot] == key,
                ..row(
                    &format!("image:{key}"),
                    &format!("이미지 {}", i + 1),
                    &format!("{} × {}", display(&v["width"]), display(&v["height"])),
                )
            });
        }
        if self.offset + 6 < choices.len() {
            rows.push(row("next", "다음 이미지", ""));
        }
        show(
            ui,
            "art",
            if self.slot == 0 {
                "표지 선택"
            } else {
                "배경 선택"
            },
            "",
            rows,
        );
        thumbnails(ui, &self.name);
    }
}
fn thumbnails(ui: &WorkEdit, provider: &str) {
    let model = ui.get_items();
    let items = model
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            if r.key.starts_with("find:") && !r.hint.is_empty() {
                Some((i, r.hint.to_string()))
            } else {
                Some((i, r.key.strip_prefix("image:")?.to_owned()))
            }
        })
        .collect::<Vec<_>>();
    let p = provider.to_owned();
    slint::spawn_local(async move {
        for (i, key) in items {
            let (tx, rx) = futures_channel::oneshot::channel();
            let provider = p.clone();
            std::thread::spawn(move || {
                let pixels = app_lib::library::MemoEditor::pc_release_cover(&provider, &key)
                    .and_then(|b| crate::works::decode_image(&b, 260, false));
                let _ = tx.send(pixels);
            });
            if let Ok(Some(pixels)) = rx.await {
                if let Some(mut item) = model.row_data(i) {
                    item.art = slint::Image::from_rgba8(pixels);
                    model.set_row_data(i, item);
                }
            }
        }
    })
    .unwrap();
}
impl State {
    pub(super) fn review_search(&mut self, ui: &WorkEdit, query: &str) {
        self.tab = "provider".into();
        self.providers = Providers {
            name: "kakao".into(),
            query: query.to_owned(),
            ..Default::default()
        };
        self.providers.search(ui);
    }
    pub(super) fn provider_open(&mut self, ui: &WorkEdit) -> Next {
        show(
            ui,
            if self.tab == "keys" {
                "keys"
            } else {
                "connections"
            },
            if self.tab == "keys" {
                "API 설정"
            } else {
                "외부 연동"
            },
            "",
            vec![],
        );
        if self.tab == "keys" {
            return call("keys", Value::Null);
        }
        call("connections", json!({"type":self.kind()}))
    }
    pub(super) fn provider_result(&mut self, ui: &WorkEdit, op: &str, v: Value) -> Next {
        let new = self.id().is_empty();
        let kind = self.kind().to_owned();
        let p = &mut self.providers;
        match op {
            "keys" => {
                let rows = ["kakao", "igdb", "tmdb", "stashdb"]
                    .iter()
                    .map(|k| {
                        row(
                            k,
                            label(k),
                            match v[k].as_bool() {
                                Some(true) => "설정됨",
                                Some(false) => "미설정",
                                None => "저장소 확인 실패",
                            },
                        )
                    })
                    .collect();
                show(
                    ui,
                    "keys",
                    "API 설정   /   Windows 자격 증명 저장소",
                    "",
                    rows,
                );
                p.connections = v;
            }
            "key-save" | "key-delete" => {
                p.message = "인증 정보 변경 완료".into();
                return self.provider_open(ui);
            }
            "connections" => {
                let mut rows = vec![];
                let providers: &[&str] = match kind.as_str() {
                    "game" => &["igdb"],
                    "movie" => &["tmdb"],
                    "manga" if new => &["mangadex"],
                    _ => &["mangadex", "kakao"],
                };
                for &k in providers {
                    let linked = &v[k];
                    if linked.is_null() || k != "igdb" {
                        rows.push(row(
                            &format!("find:{k}"),
                            label(k),
                            if linked.is_null() {
                                "작품 검색"
                            } else {
                                "다시 연결"
                            },
                        ));
                    }
                    if !linked.is_null() {
                        let synced = text(&linked["lastSyncedAt"]).get(..10).unwrap_or_default();
                        let detail = if k == "kakao" {
                            display(&linked["query"])
                        } else {
                            display(&external(linked))
                        };
                        rows.push(row(
                            &format!("refresh:{k}"),
                            &format!("{} 새로고침", label(k)),
                            &format!("연결됨   ·   {detail}   {synced}"),
                        ));
                        if k == "mangadex" {
                            rows.push(row("volumes", "권별 표지 동기화", "MangaDex"));
                        }
                        if matches!(k, "igdb" | "tmdb") {
                            rows.push(row(
                                &format!("replace:{k}"),
                                "아트워크 변경",
                                "표지와 배경을 각각 선택할 수 있습니다.",
                            ));
                        }
                    }
                }
                p.connections = v;
                show(ui, "connections", "외부 연동", "", rows);
                if new && kind == "manga" {
                    ui.set_notice("카카오 도서는 작품 추가 후 연결할 수 있습니다.".into());
                }
            }
            "search" => {
                p.results = v;
                p.groups.clear();
                if p.name == "kakao" {
                    if let Some(check) = self.review.as_ref() {
                        for (i, result) in list(&p.results).iter().enumerate() {
                            if !text(&result["groupFingerprint"]).is_empty()
                                && check.previously_linked(&result["groupFingerprint"])
                            {
                                p.groups.insert(i);
                            }
                        }
                    }
                }
                p.search(ui);
            }
            "preview" => {
                p.preview = v;
                p.art = Default::default();
                if new {
                    p.defaults();
                }
                p.preview(ui, new);
            }
            "apply" | "refresh" | "artwork" | "volumes" => {
                p.message = match text(&v["outcome"]) {
                    "pending" => "서버 처리 대기 중".into(),
                    "notDue" => "최근 확인한 서버 정보 동기화 완료".into(),
                    "failed" | "superseded" => {
                        return Err(
                            "서버에서 연결을 적용하지 못했습니다. 연결 상태를 확인하십시오.",
                        )
                    }
                    _ if op == "volumes" => format!(
                        "표지 {}개 완료 · {}개 건너뜀 · {}개 실패",
                        v["completed"], v["skipped"], v["failed"]
                    ),
                    _ if !list(&v["skippedProviderArtwork"]).is_empty() => {
                        "저장 완료 · 일부 이미지 가져오기 실패".into()
                    }
                    _ => "변경 완료".into(),
                };
                if op == "apply" && (p.name == "kakao" || ui.get_page() == "info") {
                    self.retry = Value::Null;
                }
                self.saved = true;
                let id = if new {
                    text(&v["id"])
                } else {
                    text(&self.work["id"])
                };
                if id.is_empty() {
                    return Err("등록 결과 확인 필요 · 목록을 새로고침하십시오.");
                }
                let id = id.to_owned();
                self.work["id"] = json!(id);
                return call("reopen", Value::Null);
            }
            "reopen" => {
                self.work = v;
                self.nav(ui, "provider");
                return self.provider_open(ui);
            }
            _ => return Err("연동 결과 확인 필요"),
        }
        if !p.message.is_empty() {
            ui.set_notice(std::mem::take(&mut p.message).into());
        }
        Ok(None)
    }
    pub(super) fn provider_action(&mut self, ui: &WorkEdit, op: &str, arg: &str) -> Next {
        let id = self.id().to_owned();
        let new = id.is_empty();
        let p = &mut self.providers;
        let page = ui.get_page();
        let (action, key) = arg.split_once(':').unwrap_or((arg, ""));
        match page.as_str() {
            "keys" => {
                p.name = arg.into();
                let mut rows = vec![];
                if arg == "igdb" {
                    rows.push(field(
                        "client",
                        "Client ID",
                        &Value::Null,
                        "Twitch Client ID",
                    ));
                }
                rows.push(field(
                    "secret",
                    "인증 정보",
                    &Value::Null,
                    match arg {
                        "igdb" => "Client Secret",
                        "tmdb" => "API Read Access Token",
                        "kakao" => "REST API 키",
                        _ => "API 키",
                    },
                ));
                if p.connections[arg] == true {
                    rows.push(row("delete", "저장된 인증 정보 삭제", ""));
                }
                show(ui, "key", label(arg), "저장", rows);
            }
            "key" if op == "pick" => show(
                ui,
                "remove-key",
                "저장된 인증 정보를 삭제하시겠습니까?",
                "삭제",
                vec![row(
                    "",
                    label(&p.name),
                    "이 PC의 저장된 인증 정보가 삭제됩니다.",
                )],
            ),
            "remove-key" => return call("key-delete", json!({"provider":p.name})),
            "key" => {
                let secret = value(ui, "secret");
                let client = value(ui, "client");
                if secret.is_empty() || p.name == "igdb" && client.is_empty() {
                    return Err("인증 정보 입력 필요");
                }
                return call(
                    "key-save",
                    json!({"provider":p.name,"client":client,"secret":secret}),
                );
            }
            "connections" => {
                if action == "volumes" {
                    return call("volumes", json!({"provider":"mangadex"}));
                }
                p.name = key.into();
                p.media = if p.connections[key]["mediaType"] == "tv" {
                    "tv"
                } else {
                    "movie"
                }
                .into();
                p.replace = action == "replace";
                match action {
                    "refresh" => return call("refresh", json!({"provider":key})),
                    "replace" => {
                        return call(
                            "preview",
                            json!({"provider":key,"external":external(&p.connections[key]),"mediaType":p.media}),
                        )
                    }
                    _ => {
                        p.query = text(&self.work["name"]).into();
                        p.results = Value::Null;
                        p.groups.clear();
                        p.search(ui);
                    }
                }
            }
            "search" => {
                let q = value(ui, "query");
                if action == "switch" {
                    p.media = if p.media == "tv" { "movie" } else { "tv" }.into();
                    p.results = Value::Null;
                    p.query = q;
                    p.search(ui);
                } else if action == "hit" {
                    let i = key.parse::<usize>().map_err(|_| "작품 선택 필요")?;
                    if p.name == "kakao" {
                        if !p.groups.remove(&i) {
                            if p.groups.len() >= 40 {
                                return Err("최대 40개 선택 가능");
                            }
                            p.groups.insert(i);
                        }
                        p.search(ui);
                    } else {
                        if p.name == "tmdb" {
                            if let Some(media) = p.results[i]["mediaType"].as_str() {
                                p.media = media.into();
                            }
                        }
                        return call(
                            "preview",
                            json!({"provider":p.name,"external":external(&p.results[i]),"mediaType":p.media}),
                        );
                    }
                } else if !p.groups.is_empty() && p.query == q {
                    if new {
                        return self.choose(ui);
                    }
                    return call("apply", p.kakao_request(&id));
                } else {
                    if q.is_empty() {
                        return Err("검색어 입력 필요");
                    }
                    p.query = q;
                    p.results = Value::Null;
                    p.groups.clear();
                    p.search(ui);
                    return call(
                        "search",
                        json!({"provider":p.name,"query":p.query,"mediaType":p.media}),
                    );
                }
            }
            "preview" if action == "repick" && new => p.search(ui),
            "preview" if action == "slot" => {
                p.slot = usize::from(key == "1");
                p.offset = 0;
                p.art(ui);
            }
            "art" => {
                if matches!(action, "next" | "prev") {
                    if action == "next" {
                        p.offset += 6;
                    } else {
                        p.offset = p.offset.saturating_sub(6);
                    }
                    p.art(ui);
                } else {
                    p.art[p.slot] = if action == "none" { "-" } else { key }.into();
                    p.preview(ui, new);
                }
            }
            "preview" if new => return self.choose(ui),
            "preview" => {
                let ext = external(&p.preview);
                let choice =
                    |n: usize| (!matches!(p.art[n].as_str(), "" | "-")).then_some(&p.art[n]);
                let req = match p.name.as_str() {
                    "mangadex" => {
                        let target = json!({"kind":"existing","collectionId":id});
                        json!({"target":target,"mangaId":ext})
                    }
                    "igdb" if p.replace => {
                        json!({"collectionId":id,"cover":decision(&p.art[0]),"hero":decision(&p.art[1])})
                    }
                    "igdb" => {
                        json!({"gameId":ext,"coverImageId":choice(0),"heroImageId":choice(1)})
                    }
                    _ if p.replace => {
                        json!({"collectionId":id,"poster":decision(&p.art[0]),"backdrop":decision(&p.art[1])})
                    }
                    _ => {
                        let target = json!({"kind":if p.connections["tmdb"].is_null(){"existing"}else{"reconnect"},"collectionId":id});
                        json!({"target":target,"movieId":ext,"mediaType":p.media,"posterPath":choice(0),"backdropPath":choice(1)})
                    }
                };
                return call(
                    if p.replace { "artwork" } else { "apply" },
                    json!({"provider":p.name,"external":ext,"request":req}),
                );
            }
            _ => {}
        }
        Ok(None)
    }
}
