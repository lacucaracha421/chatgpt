use super::*;
mod favorites;
mod portrait;
pub(super) use portrait::clipboard_png;
pub(super) use favorites::View;
pub(crate) use favorites::{check_favorites, check_favorite_folder};

#[derive(Default)]
pub(super) struct Links {
    index: Option<favorites::Index>,
    portrait: portrait::Portrait,
    asset: String,
    query: String,
    offset: usize,
    media: String,
    data: Value,
    selected: Value,
    favorite: Value,
    target: String,
    added: Vec<String>,
    pending: Value,
    before: Value,
    direct: bool,
    pub(super) view: Option<View>,
}
fn add_selection(count: usize) -> WorkEntry {
    row(
        if count == 0 { "" } else { "add-picked" },
        &format!("선택한 캐릭터 {count}명 추가"),
        "검색어를 바꿔도 선택은 유지됩니다.",
    )
}
fn contains(values: &Value, id: &str) -> bool {
    list(values).iter().any(|v| v == id)
}
fn find<'a>(values: &'a Value, key: &str, id: &str) -> Option<&'a Value> {
    list(values).iter().find(|v| v[key] == id)
}
fn mark(ui: &WorkEdit, key: &str) {
    if let Some((i, mut r)) = ui
        .get_items()
        .iter()
        .enumerate()
        .find(|(_, r)| r.key == key)
    {
        r.marked = !r.marked;
        ui.get_items().set_row_data(i, r);
    }
}
impl Links {
    fn request(&self) -> Next {
        call(
            "links",
            json!({"query":self.query,"media":self.media,"offset":self.offset}),
        )
    }
    fn assets(&self, ui: &WorkEdit) {
        let picker = !self.asset.is_empty();
        let mut rows = vec![field(
            "query",
            "검색어",
            &json!(self.query),
            if picker {
                "작품명"
            } else {
                "제목 또는 파일명 · 비우면 연결된 에셋 표시"
            },
        )];
        let items = if picker {
            &self.data["rows"]
        } else {
            &self.data
        };
        let query = self.query.to_lowercase();
        for a in list(items)
            .iter()
            .filter(|a| !picker || text(&a["title"]).to_lowercase().contains(&query))
            .take(if picker { 300 } else { 48 })
        {
            let id = text(&a["id"]);
            let linked = if picker {
                contains(&self.data["selected"], id)
            } else {
                a["linked"] == true
            };
            let kind = match text(&a["type"]) {
                "movie" => "영화·시리즈",
                "game" => "게임",
                "manga" => "만화",
                "image" => "이미지",
                "video" => "영상",
                _ => "에셋",
            };
            rows.push(WorkEntry {
                marked: linked,
                ..row(
                    &format!("asset:{id}"),
                    text(&a["title"]),
                    &format!(
                        "{kind}   ·   {}",
                        if linked { "연결됨" } else { "연결 가능" }
                    ),
                )
            });
        }
        let n = rows.len() - 1;
        if !picker {
            if self.offset > 0 {
                rows.insert(1, row("prev-assets", "이전 페이지", ""));
            }
            if list(items).len() > 48 {
                rows.push(row("next-assets", "다음 페이지", ""));
            }
        }
        show(
            ui,
            if picker { "asset-picker" } else { "assets" },
            if picker {
                "에셋에 연결할 작품"
            } else {
                "연결 에셋"
            },
            "검색",
            rows,
        );
        ui.set_notice(
            if !picker && n > 0 {
                "선택한 에셋을 미리 보고 연결을 관리합니다."
            } else if n == 300 {
                "첫 300개 표시 · 검색어로 범위를 좁히십시오."
            } else if n == 0 {
                "표시할 항목 없음"
            } else {
                "항목을 선택하여 연결을 관리합니다."
            }
            .into(),
        );
    }
    fn name(&self, f: &Value) -> String {
        let id = text(&f["characterId"]);
        if let Some(t) = find(&self.data["targets"], "id", id) {
            return display(&t["name"]);
        }
        if f["name"].is_string() {
            return display(&f["name"]);
        }
        "미등록 캐릭터".into()
    }
    fn favorites(&mut self, app: &Trial, ui: &WorkEdit, id: &str) {
        if let Some(index) = &self.index {
            index.draw(app, ui, &self.data);
            let chosen = index.chosen.clone();
            self.direct = false;
            self.choose(app, &chosen);
            return;
        }
        let mut rows = vec![
            row("manual", "직접 등록", "이 작품의 최애 캐릭터 추가"),
            row("choose", "에셋 캐릭터에서 선택", "기존 캐릭터와 연결"),
        ];
        let mut entries = list(&self.data["doc"]["entries"])
            .iter()
            .collect::<Vec<_>>();
        entries.sort_by_key(|f| !contains(&f["workIds"], id));
        for f in entries {
            let linked = contains(&f["workIds"], id);
            rows.push(WorkEntry {
                marked: linked,
                ..row(
                    &format!("favorite:{}", text(&f["characterId"])),
                    &self.name(f),
                    if linked {
                        "이 작품 · 프로필 편집"
                    } else {
                        "다른 작품 · 관련 작품 편집"
                    },
                )
            });
        }
        show(ui, "favorites", "최애 캐릭터", "", rows);
    }
    fn characters(&self, ui: &WorkEdit, query: &str) {
        let mut rows = vec![field(
            "query",
            "검색어",
            &json!(query),
            "캐릭터 또는 시리즈 이름",
        )];
        let batch = self.index.is_some() && self.target.is_empty();
        let count = self.added.len();
        if batch {
            rows.push(add_selection(count));
        }
        let words = query.to_lowercase();
        for t in list(&self.data["targets"]) {
            let series = text(&self.data["series"][text(&t["series"])]);
            let name = text(&t["name"]);
            let label = format!("{series} {name}").to_lowercase();
            let initials = crate::find::initials(&label);
            if !words
                .split_whitespace()
                .all(|word| label.contains(word) || initials.contains(word))
            {
                continue;
            }
            let id = text(&t["id"]);
            let exists = find(&self.data["doc"]["entries"], "characterId", id).is_some();
            if exists && (!self.target.is_empty() || self.index.is_some()) {
                continue;
            }
            rows.push(WorkEntry {
                marked: batch && self.added.iter().any(|v| v == id),
                ..row(&format!("target:{id}"), name, series)
            });
        }
        show(ui, "character-picker", "에셋 캐릭터 선택", "검색", rows);
    }
    fn profile(&self, ui: &WorkEdit, id: &str) {
        let f = &self.favorite;
        let p = &f["profile"];
        let key = text(&f["characterId"]);
        let new = key.is_empty();
        let manual = key.starts_with("manual-");
        let mut rows = vec![];
        if !new {
            rows.push(row(
                "portrait",
                "대표 이미지 변경",
                if manual {
                    "외부 파일에서 선택 · 놓기 · 붙여넣기"
                } else {
                    "연결된 이미지에서 선택"
                },
            ));
        }
        let target = find(&self.data["targets"], "id", key);
        let series = if let Some(t) = target {
            let title = text(&self.data["series"][text(&t["series"])]);
            if !text(&t["series"]).is_empty() {
                rows.push(row("favorite-folder", "에셋 폴더 열기", title));
            }
            title
        } else {
            text(&f["seriesName"])
        };
        let suggest = !new
            && !series.is_empty()
            && list(&f["workIds"]).is_empty()
            && list(&f["extraWorks"]).is_empty();
        if suggest {
            for w in list(&self.data["works"])
                .iter()
                .filter(|w| w["name"] == series)
            {
                rows.push(row(
                    &format!("work:{}", text(&w["id"])),
                    series,
                    "동명 작품 연결 제안 · 선택 후 프로필 저장",
                ));
            }
        }
        if new || manual {
            rows.push(field("name", "이름", &f["name"], "필수"));
            rows.push(field("seriesName", "시리즈", &f["seriesName"], ""));
        }
        for (k, l, h) in [
            ("originalName", "원어 이름", ""),
            ("birthMonth", "생일 · 월", "1~12"),
            ("birthDay", "생일 · 일", "1~31"),
            ("heightCm", "키", "cm"),
            ("voiceActor", "성우", ""),
            ("affiliation", "소속", ""),
            ("memo", "소개", ""),
        ] {
            rows.push(field(k, l, &p[k], h));
        }
        rows.push(field(
            "extraWorks",
            "기타 작품",
            &json!(list(&f["extraWorks"])
                .iter()
                .map(text)
                .collect::<Vec<_>>()
                .join("\n")),
            "한 줄에 한 작품",
        ));
        if manual {
            rows.push(row(
                "link",
                "에셋 캐릭터 연결",
                "현재 프로필과 관련 작품을 유지합니다.",
            ));
        }
        if !new {
            rows.push(row(
                "remove",
                "최애에서 제외",
                "모든 관련 작품의 최애 목록에서 제외합니다.",
            ));
        }
        let mut works = list(&self.data["works"]).iter().collect::<Vec<_>>();
        works.sort_by_key(|w| (w["id"] != id, !contains(&f["workIds"], text(&w["id"]))));
        for w in works {
            if suggest && w["name"] == series {
                continue;
            }
            let wid = text(&w["id"]);
            let checked = contains(&f["workIds"], wid) || new && wid == id;
            rows.push(WorkEntry {
                marked: checked,
                initial: checked,
                ..row(
                    &format!("work:{wid}"),
                    text(&w["name"]),
                    if wid == id {
                        "관련 작품 · 현재 작품"
                    } else {
                        "관련 작품"
                    },
                )
            });
        }
        let title = if new {
            "최애 캐릭터 등록".to_owned()
        } else {
            self.name(f)
        };
        show(ui, "profile", &title, "프로필 저장", rows);
    }
    fn change(&self, commands: Value) -> Next {
        call(
            "favorite-change",
            json!({"revision":self.data["doc"]["revision"],"commands":commands}),
        )
    }
    fn save_profile(&self, ui: &WorkEdit) -> Next {
        let mut cmds = vec![];
        let key = text(&self.favorite["characterId"]);
        let manual = key.is_empty() || key.starts_with("manual-");
        let id = if key.is_empty() { "manual-new" } else { key };
        let mut set = json!({});
        if manual {
            let name = value(ui, "name");
            if name.is_empty() {
                return Err("이름 입력 필요");
            }
            if key.is_empty() {
                cmds.push(json!({"op":"create","id":id,"name":name}));
            } else {
                set["name"] = json!(name);
            }
            set["seriesName"] = json!(value(ui, "seriesName"));
        }
        let mut p = json!({});
        for k in [
            "originalName",
            "voiceActor",
            "affiliation",
            "memo",
            "birthMonth",
            "birthDay",
            "heightCm",
        ] {
            let t = value(ui, k);
            if t.is_empty() {
                continue;
            }
            p[k] = match k {
                "birthMonth" | "birthDay" => {
                    json!(t.parse::<u8>().map_err(|_| "생일의 월과 일 확인 필요")?)
                }
                "heightCm" => json!(t
                    .parse::<f64>()
                    .ok()
                    .filter(|v| (30.0..=300.0).contains(v))
                    .ok_or("키 입력 확인 필요 · 30~300cm")?),
                _ => json!(t),
            };
        }
        if (p["birthMonth"].is_number() || p["birthDay"].is_number())
            && chrono::NaiveDate::from_ymd_opt(
                2000,
                p["birthMonth"].as_u64().unwrap_or(0) as u32,
                p["birthDay"].as_u64().unwrap_or(0) as u32,
            )
            .is_none()
        {
            return Err("생일의 월과 일 확인 필요");
        }
        set["profile"] = p;
        let mut ids = list(&self.favorite["workIds"]).to_vec();
        for item in ui.get_items().iter() {
            if let Some(w) = item.key.strip_prefix("work:") {
                if !item.marked {
                    ids.retain(|k| k != w);
                } else if !ids.iter().any(|k| k == w) {
                    ids.push(json!(w));
                }
            }
        }
        if ids.len() > 30 {
            return Err("관련 작품은 최대 30개까지 선택할 수 있습니다.");
        }
        set["workIds"] = json!(ids);
        set["extraWorks"] = json!(value(ui, "extraWorks")
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>());
        cmds.push(json!({"op":"update","id":id,"set":set}));
        self.change(Value::Array(cmds))
    }
}
impl Links {
    fn pick_favorite(&mut self, id: &str) {
        self.favorite = find(&self.data["doc"]["entries"], "characterId", id)
            .cloned()
            .unwrap_or_default();
    }
}
impl State {
    pub(super) fn favorite_folder(&mut self, app: &Trial, id: &str) -> Next {
        if !id.is_empty() {
            self.links.pick_favorite(id);
        }
        if app.get_safe_only() || app.get_loading() || app.get_catalog_error() {
            return Err("에셋 목록 확인 필요");
        }
        let key = text(&self.links.favorite["characterId"]);
        let target = find(&self.links.data["targets"], "id", key).ok_or("캐릭터 확인 필요")?;
        let series = text(&target["series"]);
        let folder = app
            .get_folders()
            .iter()
            .find(|f| f.series && f.id == series)
            .ok_or("시리즈 폴더 확인 필요")?;
        let filter = format!("target:{key}");
        self.action(app, "close", "")?;
        app.global::<crate::SeriesHub>()
            .set_requested(filter.into());
        app.invoke_visit(2, folder.id, folder.name);
        Ok(None)
    }
    pub(super) fn favorite_index(&mut self, app: &Trial, ui: &WorkEdit) -> Next {
        self.links.index = Some(Default::default());
        let hub = app.global::<crate::FavoriteHub>();
        hub.set_cards(Default::default());
        hub.set_scopes(Default::default());
        hub.set_series(Default::default());
        hub.set_chosen(-1);
        hub.set_ready(false);
        hub.set_browsing(true);
        self.tab = "favorites".into();
        ui.set_title("최애 캐릭터".into());
        ui.set_tabs(Default::default());
        self.links_open(ui)
    }
    pub(super) fn browsing_favorites(&self) -> bool {
        self.links.index.is_some()
    }
    pub(super) fn asset_picker(&mut self, ui: &WorkEdit, arg: &str) -> Next {
        if arg.is_empty() {
            return Err("에셋 선택 필요");
        }
        self.links.asset = arg.into();
        self.tab = "asset-picker".into();
        ui.set_title("작품 연결".into());
        ui.set_tabs(model(vec![WorkEntry {
            marked: true,
            ..row("asset-picker", "컬렉션", "")
        }]));
        call("asset-picker", json!({"asset":arg}))
    }
    pub(super) fn favorite_profile(&mut self, app: &Trial, ui: &WorkEdit) -> Next {
        if self.links.direct {
            return self.link_back(app, ui);
        }
        self.links.profile(ui, self.id());
        Ok(None)
    }
    pub(super) fn links_open(&mut self, ui: &WorkEdit) -> Next {
        let page = if self.browsing_favorites() { "favorite-grid" } else { "loading" };
        show(ui, page, "연결 정보", "", vec![]);
        match self.tab.as_str() {
            "asset-picker" => call("asset-picker", json!({"asset":self.links.asset})),
            "assets" => self.links.request(),
            _ => call("favorites", Value::Null),
        }
    }
    pub(super) fn link_result(&mut self, app: &Trial, ui: &WorkEdit, op: &str, v: Value) -> Next {
        match op {
            "links" | "asset-picker" => {
                if op == "links" && list(&v).is_empty() && self.links.offset > 0 {
                    self.links.offset = self.links.offset.saturating_sub(48);
                    return self.links.request();
                }
                ui.set_media(self.links.media.as_str().into());
                self.links.data = v;
                self.links.assets(ui);
            }
            "cover" | "membership" => {
                if op == "cover" {
                    self.work = v;
                }
                self.asset_changed = true;
                self.saved = !self.id().is_empty();
                return self.links_open(ui);
            }
            "favorite-files" | "portrait-file" | "portrait-paste" => {
                self.links.portrait.loaded(ui, op, v);
            }
            "favorites" => {
                self.links.data = v;
                let id = self.id().to_owned();
                self.links.favorites(app, ui, &id);
            }
            "favorite-change" => {
                self.links.data["doc"] = v;
                self.links.before = Value::Null;
                let id = self.id().to_owned();
                self.links.favorites(app, ui, &id);
                if !self.browsing_favorites() {
                    ui.set_notice("최애 캐릭터 저장 완료".into());
                }
            }
            _ => return Err("연결 결과 확인 필요"),
        }
        Ok(None)
    }
    pub(super) fn link_back(&mut self, app: &Trial, ui: &WorkEdit) -> Next {
        if self.tab == "favorites" {
            let id = self.id().to_owned();
            self.links.favorites(app, ui, &id);
        } else {
            self.links.assets(ui);
        }
        Ok(None)
    }
    pub(super) fn link_action(&mut self, app: &Trial, ui: &WorkEdit, op: &str, arg: &str) -> Next {
        let id = self.id().to_owned();
        let l = &mut self.links;
        if ui.get_page() == "favorite-cover" {
            return l.portrait_action(ui, op, arg);
        }
        if op == "submit" {
            return match ui.get_page().as_str() {
                "assets" | "asset-picker" => {
                    l.query = value(ui, "query");
                    if l.asset.is_empty() {
                        l.offset = 0;
                        return l.request();
                    }
                    l.assets(ui);
                    Ok(None)
                }
                "asset-detail" => {
                    let (a, w) = if l.asset.is_empty() {
                        (text(&l.selected["id"]), id.as_str())
                    } else {
                        (l.asset.as_str(), text(&l.selected["id"]))
                    };
                    let remove = l.selected["linked"] == true;
                    call(
                        "membership",
                        json!({"assetIds":[a],"addCollectionIds":if remove{json!([])}else{json!([w])},"removeCollectionIds":if remove{json!([w])}else{json!([])}}),
                    )
                }
                "profile" => l.save_profile(ui),
                "character-picker" => {
                    l.characters(ui, &value(ui, "query"));
                    Ok(None)
                }
                "confirm-link" => l.change(l.pending.clone()),
                _ => Ok(None),
            };
        }
        let (action, key) = arg.split_once(':').unwrap_or((arg, ""));
        if ui.get_page() == "favorite-grid" {
            let index = l.index.as_mut().ok_or("최애 목록 확인 필요")?;
            let id = key.strip_prefix("favorite:").unwrap_or_default();
            match action {
                "scope" | "series" => {
                    if action == "scope" {
                        index.scope = key.into();
                        index.series.clear();
                    } else {
                        index.series = key.into();
                    }
                    l.favorites(app, ui, "");
                    return Ok(None);
                }
                "show" => {
                    l.choose(app, id);
                    return Ok(None);
                }
                "move" => {
                    let (to, id) = key.split_once(":favorite:").ok_or("이동 위치 확인 필요")?;
                    let to = to.parse().map_err(|_| "이동 위치 확인 필요")?;
                    return l.reorder(app, ui, to, id);
                }
                "portrait" | "remove" => {
                    l.pick_favorite(id);
                    l.direct = true;
                    ui.set_tabs(model(vec![row("favorites", "최애 목록", "")]))
                }
                "manual" | "favorite" | "choose" => {
                    ui.set_tabs(model(vec![row("favorites", "최애 목록", "")]))
                }
                _ => return Ok(None),
            }
        }
        match action {
            "media" if l.asset.is_empty() => {
                l.media = key.into();
                l.query = value(ui, "query");
                l.offset = 0;
                return l.request();
            }
            "next-assets" | "prev-assets" => {
                l.offset = if action == "next-assets" {
                    l.offset + 48
                } else {
                    l.offset.saturating_sub(48)
                };
                return l.request();
            }
            "asset" => {
                let picker = !l.asset.is_empty();
                l.selected = find(if picker { &l.data["rows"] } else { &l.data }, "id", key)
                    .ok_or("항목 확인 필요")?
                    .clone();
                if picker {
                    l.selected["linked"] = json!(contains(&l.data["selected"], key));
                }
                let linked = l.selected["linked"] == true;
                let mut rows = vec![row(
                    "",
                    text(&l.selected["title"]),
                    if linked { "연결됨" } else { "미연결" },
                )];
                if linked && !picker && l.selected["type"] == "image" {
                    rows.push(row(
                        "cover",
                        "대표 에셋으로 지정",
                        "작품 표지가 없을 때 사용합니다.",
                    ));
                }
                show(
                    ui,
                    "asset-detail",
                    "작품과 에셋 연결",
                    if linked { "연결 해제" } else { "연결" },
                    rows,
                );
            }
            "cover" => return call("cover", json!({"asset":l.selected["id"]})),
            "portrait" => return l.open_portrait(ui),
            "manual" | "favorite" => {
                l.pick_favorite(key);
                l.profile(ui, &id);
            }
            "work" => mark(ui, arg),
            "choose" | "link" => {
                l.added.clear();
                l.target = if action == "link" {
                    display(&l.favorite["characterId"])
                } else {
                    String::new()
                };
                l.characters(ui, "");
            }
            "target" if l.index.is_some() && l.target.is_empty() => {
                if let Some(i) = l.added.iter().position(|v| v == key) {
                    l.added.remove(i);
                } else {
                    if l.added.len() + list(&l.data["doc"]["entries"]).len() >= 300 {
                        return Err("최애 캐릭터 최대 300명");
                    }
                    l.added.push(key.into());
                }
                mark(ui, arg);
                let count = l.added.len();
                ui.get_items().set_row_data(1, add_selection(count));
            }
            "add-picked" if !l.added.is_empty() => {
                return l.change(json!([{"op":"add","ids":l.added}]))
            }
            "target" => {
                let mut commands = vec![];
                if !l.target.is_empty() {
                    commands.push(json!({"op":"link","id":l.target,"characterId":key}));
                } else {
                    let mut works =
                        if let Some(f) = find(&l.data["doc"]["entries"], "characterId", key) {
                            list(&f["workIds"]).to_vec()
                        } else {
                            commands.push(json!({"op":"add","ids":[key]}));
                            vec![]
                        };
                    if !works.iter().any(|w| w == &id) {
                        works.push(json!(id));
                    }
                    commands.push(json!({"op":"update","id":key,"set":{"workIds":works}}));
                }
                if l.target.is_empty() {
                    return l.change(Value::Array(commands));
                }
                l.pending = Value::Array(commands);
                let name = find(&l.data["targets"], "id", key)
                    .map(|t| text(&t["name"]))
                    .unwrap_or_default();
                show(
                    ui,
                    "confirm-link",
                    "에셋 캐릭터 연결",
                    "연결",
                    vec![row(
                        "",
                        name,
                        "직접 등록한 최애 캐릭터와 연결합니다.",
                    )],
                );
            }
            "remove" => {
                l.pending = json!([{"op":"remove","ids":[l.favorite["characterId"]]}]);
                show(
                    ui,
                    "confirm-link",
                    "최애에서 제외",
                    "제외",
                    vec![row(
                        "",
                        &l.name(&l.favorite),
                        "최애 프로필과 관련 작품 정보가 삭제됩니다.",
                    )],
                );
            }
            _ => {}
        }
        Ok(None)
    }
}
