//! Native appearance discovery. Keep image hashes, revisions and decisions
//! inside the original snapshot. Slint can only select rows from that snapshot.
mod groups;
use crate::{home_notes::Editor, Discovery, DiscoveryTile, Trial};
use groups::{label, matched, Catalog};
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map(Vec::as_slice).unwrap_or_default()
}
type Response = Result<Value, &'static str>;
#[derive(Default)]
struct Draft {
    added: HashSet<usize>,
    name: Option<String>,
    target: Option<Option<usize>>,
    folder: Option<usize>,
    forget: bool,
    expanded: bool,
    recommended: bool,
}
#[derive(Default)]
struct State {
    catalog: Catalog,
    current: usize,
    held: bool,
    drafts: HashMap<usize, Draft>,
    edits: HashMap<(usize, String), bool>,
    pages: [usize; 3],
    picker: String,
    options: Vec<usize>,
    hints: HashMap<Vec<String>, Value>,
    waiting: Vec<String>,
    rows: [Vec<usize>; 3],
    photos: Vec<(usize, String)>,
    request: Value,
    full: String,
    cache: HashMap<String, Image>,
    checked: HashSet<String>,
    inbox: Value,
}
fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}
fn tile(
    index: usize,
    title: &str,
    caption: String,
    selected: bool,
    disabled: bool,
) -> DiscoveryTile {
    DiscoveryTile {
        index: index as i32,
        title: title.into(),
        caption: caption.into(),
        selected,
        disabled,
        ..Default::default()
    }
}
impl State {
    // Keep other visual groups and drafts available after registration.
    // Only the returned identity and revision can authorize the next append.
    fn registered(&mut self, mut target: Value) {
        let id = text(&target, "id").to_owned();
        let mut linked = list(&self.request["existing"], "tags").to_vec();
        if let Some(tag) = self.request["linkTag"].as_str() {
            linked.push(tag.into());
        }
        target["seriesId"] = self.request["seriesId"].clone();
        target["tags"] = Value::Array(linked.clone());
        let cat = &mut self.catalog;
        let decided = cat.decided.entry(id.clone()).or_default();
        for row in list(&self.request, "images") {
            decided.insert(text(row, "assetId").into());
        }
        if let Some(existing) = cat.targets.iter_mut().find(|v| v["id"] == id.as_str()) {
            *existing = target;
        } else {
            cat.targets.push(target);
        }
        for (i, group) in cat.groups.iter_mut().enumerate() {
            if i == self.current
                || self
                    .drafts
                    .get(&self.current)
                    .is_some_and(|d| d.added.contains(&i) && group.held == self.held)
                || (!group.tag.is_empty() && linked.iter().any(|tag| tag == group.tag.as_str()))
            {
                group.done = true;
            }
        }

        self.pages[1..].fill(0);
        self.inbox = Value::Null;
        self.hints.clear();
    }
    // Keep indices stable while new visual matches arrive. Never silently
    // replace an existing target revision underneath an open draft.
    fn absorb(&mut self, mut scan: Catalog) {
        let cat = &mut self.catalog;
        if cat.groups.is_empty() {
            self.catalog = scan;
            return;
        }
        for target in scan.targets.drain(..) {
            if !cat.targets.iter().any(|t| t["id"] == target["id"]) {
                cat.targets.push(target);
            }
        }
        let key = |g: &groups::Group| {
            (
                g.series.clone(),
                g.tag.clone(),
                if g.tag.is_empty() {
                    text(&g.images[0], "assetId").to_owned()
                } else {
                    String::new()
                },
            )
        };
        let positions: HashMap<_, _> = cat
            .groups
            .iter()
            .enumerate()
            .map(|(index, g)| (key(g), index))
            .collect();
        for mut group in scan.groups {
            if let Some(&index) = positions.get(&key(&group)) {
                let prior = &cat.groups[index];
                if prior.done {
                    continue;
                }
                let pinned = index == self.current
                    || self.drafts.contains_key(&index)
                    || self.drafts.values().any(|d| d.added.contains(&index));
                if pinned {
                    // Preserve an open proposal while its extra photos arrive.
                    group.held = group.postponed || (prior.held && !prior.postponed);
                    let old: HashSet<_> = prior.images.iter().map(|v| text(v, "assetId")).collect();
                    for image in &group.images {
                        let id = text(image, "assetId");
                        if !old.contains(id) {
                            group.review.insert(id.to_owned());
                        }
                    }
                }
                cat.groups[index] = group;
            } else {
                cat.groups.push(group);
            }
        }
    }
    fn refresh(&mut self, app: &Trial) -> Vec<String> {
        let ui = app.global::<Discovery>();
        let cat = &self.catalog;
        let groups = &cat.groups;
        let ids = |held: bool| {
            groups
                .iter()
                .enumerate()
                .filter_map(|(i, g)| (!g.done && g.held == held && g.proposed()).then_some(i))
                .collect::<Vec<_>>()
        };
        let ready = ids(false);
        let held = ids(true);
        ui.set_ready(ready.len() as i32);
        ui.set_held(held.len() as i32);
        ui.set_deferred(self.held);

        self.rows[0] = if self.held { held } else { ready };
        self.rows[1].clear();
        self.rows[2].clear();
        self.request = Value::Null;
        self.photos.clear();
        self.waiting.clear();
        if !self.rows[0].contains(&self.current) {
            self.current = self.rows[0].first().copied().unwrap_or(usize::MAX);
        }
        ui.set_available(self.current != usize::MAX);
        if self.current == usize::MAX {
            ui.set_count(0);
            ui.set_valid(false);
            ui.set_name(Default::default());
        }
        ui.set_picker(self.picker.clone().into());
        let Some(g) = groups.get(self.current) else {
            ui.set_groups(Default::default());
            ui.set_peers(Default::default());
            ui.set_photos(Default::default());
            return vec![];
        };
        ui.set_postponed(g.postponed);
        let draft = self.drafts.entry(self.current).or_default();
        let mut peers = groups
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                *i != self.current
                    && !p.done
                    && p.held == self.held
                    && p.series == g.series
                    && !p
                        .images
                        .iter()
                        .any(|v| g.images.iter().any(|x| x["assetId"] == v["assetId"]))
            })
            .map(|(i, p)| {
                (
                    i,
                    p.index
                        .and_then(|n| g.nearest.iter().position(|a| *a == n))
                        .unwrap_or(usize::MAX),
                )
            })
            .collect::<Vec<_>>();
        peers.sort_by_key(|v| v.1);
        let strong = peers
            .iter()
            .filter_map(|&(i, rank)| {
                (rank < g.strong && (g.tag.is_empty() || groups[i].tag.is_empty())).then_some(i)
            })
            .collect::<HashSet<_>>();
        let mut combined = vec![self.current];
        for &(i, _) in &peers {
            let added = draft.added.contains(&i);
            if added {
                combined.push(i);
            }
            if added || !draft.recommended || strong.is_empty() || strong.contains(&i) {
                self.rows[1].push(i);
            }
        }
        ui.set_filterable(!strong.is_empty() && strong.len() < peers.len());
        ui.set_recommended(draft.recommended);
        ui.set_has_peers(!peers.is_empty());
        ui.set_named(!g.tag.is_empty());
        ui.set_expand(!peers.is_empty() && (g.tag.is_empty() || draft.expanded));
        let mut owners = HashMap::new();
        let mut review = HashSet::new();
        let mut extra = HashSet::new();
        for &i in &combined {
            for image in &groups[i].images {
                owners.entry(text(image, "assetId")).or_insert(i);
            }
            review.extend(groups[i].review.iter().map(String::as_str));
            extra.extend(groups[i].extra.iter().map(String::as_str));
        }
        self.checked = owners
            .iter()
            .filter_map(|(&id, &i)| {
                self.edits
                    .get(&(i, id.to_owned()))
                    .copied()
                    .unwrap_or(!review.contains(id))
                    .then(|| id.to_owned())
            })
            .collect();
        let checked = |_: usize, id: &str| self.checked.contains(id);
        let mut seen = HashSet::new();
        let mut sample = vec![];
        let mut sample_ids = HashSet::new();
        let mut checked_rows = Vec::new();
        for &i in &combined {
            checked_rows.push(
                groups[i]
                    .images
                    .iter()
                    .filter(|v| checked(i, text(v, "assetId")))
                    .collect::<Vec<_>>(),
            );
        }
        for pos in 0..combined
            .iter()
            .map(|&i| groups[i].images.len())
            .max()
            .unwrap_or_default()
        {
            for (k, &i) in combined.iter().enumerate() {
                if let Some(v) = groups[i].images.get(pos) {
                    let id = text(v, "assetId");
                    if seen.insert(id) {
                        self.photos.push((owners[id], id.into()));
                    }
                }
                if let Some(v) = checked_rows[k].get(pos) {
                    let id = text(v, "assetId");
                    if sample_ids.insert(id) {
                        sample.push(id.to_owned());
                    }
                }
            }
        }
        let mut hint = String::new();
        let mut tag = g.tag.clone();
        let mut name = label(&tag);
        if tag.is_empty() && (1..=200).contains(&sample.len()) {
            sample.truncate(3);
            if let Some(v) = self.hints.get(&sample) {
                tag = text(v, "character").to_owned();
                name = label(&tag);
                if tag.is_empty() {
                    tag = text(v, "registeredTag").into();
                }
                hint = if v.is_null() {
                    "추천 단서 부족".into()
                } else if v["error"].is_string() {
                    text(v, "error").into()
                } else {
                    format!("추천 작품  {}", text(v, "work").replace('_', " "))
                };
            } else {
                self.waiting = sample;
            }
        }
        let suggested = matched(&cat.targets, &g.series, &tag, &name);
        let target = draft.target.unwrap_or_else(|| {
            if draft.name.is_none() {
                suggested
            } else {
                None
            }
        });
        let existing = target.map(|i| &cat.targets[i]);
        let blocked = |id: &str| {
            existing
                .and_then(|t| cat.decided.get(text(t, "id")))
                .is_some_and(|pairs| pairs.contains(id))
        };
        let mut selected = Vec::new();
        let mut selected_ids = HashSet::new();
        let mut valid = true;
        for row in &mut checked_rows {
            row.retain(|v| !blocked(text(v, "assetId")));
            valid &= !row.is_empty();
        }
        for pos in 0..checked_rows.iter().map(Vec::len).max().unwrap_or_default() {
            for row in &checked_rows {
                if let Some(v) = row.get(pos) {
                    if selected_ids.insert(text(v, "assetId")) {
                        selected.push(*v);
                    }
                }
            }
        }
        let remember = !tag.is_empty()
            && !cat
                .targets
                .iter()
                .any(|v| list(v, "tags").iter().any(|s| s == tag.as_str()));
        let folder = draft.folder.map(|i| &cat.folders[i]);
        let count = selected.len();
        if count > 200 {
            hint = "한 번에 최대 200장까지 등록 가능".into();
        } else if !valid {
            hint = "각 묶음에서 한 장 이상 선택 필요".into();
        } else if let Some(t) = existing {
            hint = format!(
                "기존 캐릭터 ‘{}’에 선택한 이미지만 추가합니다.",
                text(t, "name")
            );
        } else if !name.is_empty() {
            hint.push_str(&format!("   추천 이름  {name}"));
        }
        ui.set_finding(hint.is_empty() && !self.waiting.is_empty() && app.get_auto_assets());
        ui.set_hint(hint.into());
        ui.set_heading(format!("{}  ·  {count} / {}장", g.title, self.photos.len()).into());
        ui.set_target(existing.map_or("새 캐릭터", |v| text(v, "name")).into());
        ui.set_folder(folder.map_or("그룹 없음", |v| text(v, "name")).into());
        ui.set_existing(existing.is_some());
        ui.set_name(draft.name.as_ref().unwrap_or(&name).as_str().into());
        ui.set_remember(remember && !draft.forget);
        ui.set_linkable(remember);
        ui.set_count(count as i32);
        ui.set_valid(valid && (1..=200).contains(&count));
        if ui.get_valid() {
            self.request = json!({"seriesId":g.series,"images":selected,"existing":existing,
              "groupId":folder.filter(|_|existing.is_none()).map(|v|&v["id"]),
              "linkTag":(remember&&!draft.forget).then_some(tag)});
        }
        if matches!(self.picker.as_str(), "targets" | "folders") {
            let targets = self.picker == "targets";
            let source = if targets { &cat.targets } else { &cat.folders };
            self.options = source
                .iter()
                .enumerate()
                .filter_map(|(i, v)| (v["seriesId"] == g.series).then_some(i))
                .collect();
            let group = |i: usize| {
                cat.folders
                    .iter()
                    .find(|f| list(f, "targetIds").iter().any(|id| *id == source[i]["id"]))
            };
            if targets {
                self.options.sort_by_key(|&i| {
                    let chosen =
                        folder.is_some_and(|f| group(i).is_some_and(|g| g["id"] == f["id"]));
                    (!chosen, text(&source[i], "name"))
                });
            }
            let mut rows: Vec<slint::SharedString> = vec![if targets {
                "새 캐릭터".into()
            } else {
                "그룹 없음".into()
            }];
            rows.extend(self.options.iter().map(|&i| {
                let place = group(i).filter(|_| targets).map_or("", |g| text(g, "name"));
                format!(
                    "{}{}{place}{}",
                    text(&source[i], "name"),
                    if place.is_empty() { "" } else { "  ·  " },
                    if targets && suggested == Some(i) {
                        " · 추천"
                    } else {
                        ""
                    }
                )
                .into()
            }));
            ui.set_options(model(rows));
        }
        self.rows[2] = (0..self.photos.len()).collect();
        let mut missing = Vec::new();
        for (section, size) in [8, 4, 8].into_iter().enumerate() {
            let rows = &self.rows[section];
            let last = rows.len().saturating_sub(1) / size;
            self.pages[section] = self.pages[section].min(last);
            let page = self.pages[section];
            let mut tiles = Vec::new();
            for &i in rows.iter().skip(page * size).take(size) {
                let (id, mut item) = if section == 2 {
                    let (owner, id) = &self.photos[i];

                    let mark = if blocked(id) {
                        "처리됨"
                    } else if review.contains(id.as_str()) {
                        "확인 필요"
                    } else if extra.contains(id.as_str()) {
                        "이름 일치"
                    } else {
                        ""
                    };
                    (
                        id.as_str(),
                        tile(
                            i,
                            "",
                            mark.into(),
                            checked(*owner, id) && !blocked(id),
                            blocked(id),
                        ),
                    )
                } else {
                    let p = &groups[i];
                    let added = draft.added.contains(&i);
                    let title = if p.tag.is_empty() {
                        p.title.clone()
                    } else {
                        label(&p.tag)
                    };
                    let prefix: &str = if added {
                        "✓ 함께 등록"
                    } else if section == 0 && !p.tag.is_empty() {
                        &p.title
                    } else if section == 1 && strong.contains(&i) {
                        "외형 추천"
                    } else {
                        ""
                    };
                    (
                        text(&p.images[0], "assetId"),
                        tile(
                            i,
                            &title,
                            format!("{}  {}장", prefix, p.images.len()),
                            if section == 0 {
                                i == self.current
                            } else {
                                added
                            },
                            false,
                        ),
                    )
                };
                if let Some(image) = self.cache.get(id) {
                    item.photo = image.clone();
                } else if section != 1 || ui.get_expand() {
                    missing.push(id.to_owned());
                }
                tiles.push(item);
            }
            let status = format!("{} / {}", page + 1, last + 1).into();
            match section {
                0 => {
                    ui.set_groups(model(tiles));
                    ui.set_group_page(status);
                }
                1 => {
                    ui.set_peers(model(tiles));
                    ui.set_peer_page(status);
                }
                _ => {
                    ui.set_photos(model(tiles));
                    ui.set_photo_page(status);
                }
            }
        }
        missing
    }
}

fn allowed(app: &Trial) -> bool {
    app.get_allow_asset_edit() && !app.get_safe_only() && !app.get_private_mode()
}
fn load(root: &Path, id: &str, full: bool) -> Option<slint::SharedPixelBuffer<slint::Rgb8Pixel>> {
    let asset = crate::library::refresh(root, id).ok().flatten()?;
    let source = crate::layout::Images::catalog(vec![asset]);
    crate::loader::decode(None, &source, 0, full).ok()
}
struct Controller {
    root: Option<PathBuf>,
    writer: Box<dyn Fn() -> Option<Arc<Editor>>>,
    editor: RefCell<Option<Arc<Editor>>>,
    state: RefCell<State>,
    scope: RefCell<String>,
    version: Cell<u64>,
    loading: Cell<bool>,
    hinting: Cell<bool>,
}
impl Controller {
    fn background<T: Send + 'static>(
        self: &Rc<Self>,
        app: &Trial,
        write: bool,
        job: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&Rc<Self>, &Trial, T) + 'static,
    ) {
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send(job());
        });
        let (weak, owner, version) = (app.as_weak(), self.clone(), self.version.get());
        slint::spawn_local(async move {
            let response = rx.await;
            let Some(app) = weak.upgrade() else { return };
            if owner.version.get() != version || !allowed(&app) {
                if write {
                    let ui = app.global::<Discovery>();
                    ui.set_saving(false);
                    ui.invoke_updated();
                }
                return;
            }
            if let Ok(value) = response {
                then(&owner, &app, value);
            } else {
                let ui = app.global::<Discovery>();
                ui.set_saving(false);
                ui.set_busy(false);
                ui.set_problem("다시 검색 필요".into());
            }
        })
        .unwrap();
    }
    fn query(
        self: &Rc<Self>,
        app: &Trial,
        op: &'static str,
        data: Value,
        then: impl FnOnce(&Rc<Self>, &Trial, Response) + 'static,
    ) {
        let editor = self.editor.borrow().clone().or_else(|| (self.writer)());
        let root = self.root.clone();
        self.background(
            app,
            matches!(op, "register" | "ignore"),
            move || {
                #[cfg(feature = "home-account")]
                {
                    let lease = crate::asset_actions::editing::editor(root, editor)?;
                    let result = lease.inner.discovery(op, &data);
                    Ok((lease, result))
                }
                #[cfg(not(feature = "home-account"))]
                {
                    let _ = (editor, root, data, op);
                    Err::<(Arc<Editor>, Response), _>("읽기 전용")
                }
            },
            move |owner, app, result: Result<_, &'static str>| {
                let result = result.and_then(|(lease, out)| {
                    owner.editor.replace(Some(lease));
                    out
                });
                then(owner, app, result);
            },
        );
    }
    fn render(self: &Rc<Self>, app: &Trial) {
        let ids = self.state.borrow_mut().refresh(app);
        if let Some(root) = self
            .root
            .clone()
            .filter(|_| !ids.is_empty() && !self.loading.get())
        {
            self.loading.set(true);
            self.background(
                app,
                false,
                move || {
                    ids.into_iter()
                        .map(|id| {
                            let image = load(&root, &id, false);
                            (id, image)
                        })
                        .collect::<Vec<_>>()
                },
                |owner, app, photos| {
                    owner.loading.set(false);
                    let mut state = owner.state.borrow_mut();
                    if state.cache.len() > 96 {
                        state.cache.clear();
                    }
                    for (id, image) in photos {
                        state
                            .cache
                            .insert(id, image.map(|v| Image::from_rgb8(v)).unwrap_or_default());
                    }
                    drop(state);
                    owner.render(app);
                },
            );
        }
        let sample = self.state.borrow().waiting.clone();
        if app.get_auto_assets() && !sample.is_empty() && !self.hinting.replace(true) {
            self.query(app, "hint", json!(sample), move |owner, app, response| {
                owner.hinting.set(false);
                owner
                    .state
                    .borrow_mut()
                    .hints
                    .insert(sample, response.unwrap_or_else(|s| json!({"error":s})));
                if !app.global::<Discovery>().get_saving() {
                    owner.render(app);
                }
            });
        }
    }
    fn reset(&self, app: &Trial) {
        self.version.set(self.version.get() + 1);
        self.state.take();
        self.editor.take();
        self.loading.set(false);
        self.hinting.set(false);
        let ui = app.global::<Discovery>();
        ui.set_open(false);
        ui.set_busy(false);
        ui.set_scanning(false);
        ui.set_problem(Default::default());
        ui.set_notice(Default::default());
        ui.set_zoom(false);
        ui.set_preview(Default::default());
        ui.set_options(Default::default());
        ui.set_name(Default::default());
        ui.set_heading(Default::default());
        self.state.borrow_mut().refresh(app);
    }
    fn catalog(&self, app: &Trial, inbox: &Value, scan: &Value) -> Catalog {
        let scope = self.scope.borrow();
        let mut catalog = Catalog::merge(inbox, scan, &scope);
        let keys = app.global::<Discovery>().get_postponed_keys();
        if keys.row_count() > 0 {
            let saved: HashSet<_> = keys.iter().map(|k| k.to_string()).collect();
            for group in &mut catalog.groups {
                group.postponed = saved.contains(&group.key(&scope));
                group.held |= group.postponed;
            }
        }
        catalog
    }
    fn start(self: &Rc<Self>, app: &Trial) {
        let lease = self.editor.take();
        self.reset(app);
        self.editor.replace(lease);
        let ui = app.global::<Discovery>();
        ui.set_open(true);
        ui.set_busy(true);
        self.query(app, "inbox", Value::Null, |owner, app, result| {
            let ui = app.global::<Discovery>();
            ui.set_busy(false);
            let inbox = match result {
                Ok(v) => v,
                Err(e) => {
                    ui.set_problem(e.into());
                    return;
                }
            };
            owner.state.borrow_mut().catalog = owner.catalog(app, &inbox, &Value::Null);
            owner.render(app);
            owner.state.borrow_mut().inbox = inbox;
            if app.get_auto_assets() || !owner.scope.borrow().is_empty() {
                owner.scan(app);
            }
        });
    }
    fn scan(self: &Rc<Self>, app: &Trial) {
        let owner = self;
        let ui = app.global::<Discovery>();
        if ui.get_scanning() {
            return;
        }
        ui.set_scanning(true);
        if owner.state.borrow().inbox.is_null() {
            self.query(app, "inbox", Value::Null, |owner, app, response| {
                let ui = app.global::<Discovery>();
                ui.set_scanning(false);
                if ui.get_saving() {
                    return;
                }
                match response {
                    Ok(inbox) => {
                        owner.state.borrow_mut().inbox = inbox;
                        owner.scan(app);
                    }
                    Err(e) => ui.set_problem(e.into()),
                }
            });
            return;
        }
        let inbox = owner.state.borrow().inbox.clone();
        owner.query(
            app,
            "scan",
            Value::String(owner.scope.borrow().clone()),
            move |owner, app, out| {
                let ui = app.global::<Discovery>();
                ui.set_scanning(false);
                if ui.get_saving() || owner.state.borrow().inbox.is_null() {
                    return;
                }
                let scan = match out {
                    Ok(v) => v,
                    Err(e) => {
                        ui.set_notice(e.into());
                        return;
                    }
                };
                if scan["named"] == false {
                    ui.set_notice("이름 비교 실패 · 태그와 외형에 따른 제안만 표시".into());
                } else if scan["skipped"].as_u64().unwrap_or(0) > 0 {
                    ui.set_notice(format!("이미지 {}장 이름 읽기 실패", scan["skipped"]).into());
                }
                let catalog = owner.catalog(app, &inbox, &scan);
                owner.state.borrow_mut().absorb(catalog);
                owner.render(app);
            },
        );
    }
    fn run(self: &Rc<Self>, app: &Trial, op: &str, i: usize) {
        let ui = app.global::<Discovery>();
        if !allowed(app) || !ui.get_open() || ui.get_busy() || ui.get_saving() {
            return;
        }
        let mut s = self.state.borrow_mut();
        let c = s.current;
        ui.set_problem(Default::default());
        if op == "scan" {
            drop(s);
            self.scan(app);
            return;
        }
        if op == "reload" {
            drop(s);
            self.start(app);
            return;
        }
        if op == "back" {
            s.picker.clear();
            s.full.clear();
            ui.set_zoom(false);
            ui.set_preview(Default::default());
        } else if op == "edit" {
            s.drafts.entry(c).or_default().name = Some(ui.get_name().to_string());
            return;
        } else if matches!(op, "register" | "ignore") {
            let data = if op == "register" {
                if s.request.is_null() {
                    return;
                }
                let mut data = s.request.clone();
                let name = if data["existing"].is_null() {
                    ui.get_name().trim().to_owned()
                } else {
                    text(&data["existing"], "name").into()
                };
                if name.is_empty() {
                    return;
                }
                data["displayName"] = name.into();
                data
            } else {
                let Some(group) = s.catalog.groups.get(c) else {
                    return;
                };
                json!({"tag":group.tag})
            };
            drop(s);
            ui.set_saving(true);
            let op = match op {
                "ignore" => "ignore",
                _ => "register",
            };
            self.query(app, op, data, move |owner, app, result| {
                let ui = app.global::<Discovery>();
                ui.set_saving(false);
                match result {
                    Ok(v) => {
                        ui.invoke_updated();
                        if ui.get_open() && allowed(app) {
                            if op == "register" {
                                ui.set_notice(format!("{} · 등록 완료", text(&v, "name")).into());
                                owner.state.borrow_mut().registered(v);
                                owner.render(app);
                            } else {
                                let list = app.global::<crate::Organizer>();
                                list.set_ignored_count(list.get_ignored_count() + 1);
                                owner.start(app);
                            }
                        }
                    }
                    Err(e) => ui.set_problem(e.into()),
                }
            });
            return;
        } else {
            match op {
                "tab" => {
                    s.held = i == 1;
                    s.pages = [0; 3];
                }
                "group" if s.rows[0].contains(&i) => {
                    s.current = i;
                    s.pages[1..].fill(0);
                }
                "move" if i < 6 => {
                    let p = &mut s.pages[i / 2];
                    *p = if i % 2 == 0 {
                        p.saturating_sub(1)
                    } else {
                        *p + 1
                    };
                }
                "hold" => {
                    if let Some(g) = s.catalog.groups.get_mut(c) {
                        if g.held && !g.postponed {
                            return;
                        }
                        let key = g.key(&self.scope.borrow());
                        let mut saved: Vec<_> = ui
                            .get_postponed_keys()
                            .iter()
                            .filter(|k| k.as_str() != key)
                            .collect();
                        g.postponed = !g.postponed;
                        g.held = g.postponed;
                        if g.postponed {
                            saved.push(key.into());
                        }
                        ui.set_postponed_keys(model(saved));
                    }
                }
                "peers" if s.rows[1].contains(&i) => {
                    let draft = s.drafts.entry(c).or_default();
                    if !draft.added.remove(&i) {
                        draft.added.insert(i);
                    }
                    s.pages[2] = 0;
                }
                "photo" | "zoom" => {
                    let Some((owner, id)) = s.photos.get(i).cloned() else {
                        return;
                    };
                    if op == "zoom" {
                        let Some(root) = self.root.clone() else {
                            return;
                        };
                        s.full = id.clone();
                        ui.set_preview(s.cache.get(&id).cloned().unwrap_or_default());
                        ui.set_zoom(true);
                        drop(s);
                        self.background(
                            app,
                            false,
                            move || {
                                let v = load(&root, &id, true);
                                (id, v)
                            },
                            |owner, app, (id, image)| {
                                if owner.state.borrow().full == id {
                                    if let Some(v) = image {
                                        app.global::<Discovery>().set_preview(Image::from_rgb8(v));
                                    }
                                }
                            },
                        );
                        return;
                    }
                    let default = s.checked.contains(&id);
                    let e = s.edits.entry((owner, id)).or_insert(default);
                    *e = !*e;
                }
                "expand" | "remember" | "filter" => {
                    let d = s.drafts.entry(c).or_default();
                    match op {
                        "expand" => d.expanded = !d.expanded,
                        "remember" => d.forget = !d.forget,
                        _ => d.recommended = !d.recommended,
                    }
                }
                "folders" | "targets" => s.picker = op.into(),
                "pick" => {
                    let dest = i.checked_sub(1).and_then(|n| s.options.get(n)).copied();
                    let target = s.picker == "targets";
                    let d = s.drafts.entry(c).or_default();
                    if target {
                        d.target = Some(dest);
                    } else {
                        d.folder = dest;
                    }
                    s.picker.clear();
                }
                _ => return,
            }
        }
        drop(s);
        self.render(app);
    }
}

pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
) {
    let owner = Rc::new(Controller {
        root,
        writer: Box::new(writer),
        editor: Default::default(),
        scope: Default::default(),
        state: Default::default(),
        version: Default::default(),
        loading: Default::default(),
        hinting: Default::default(),
    });
    let ui = app.global::<Discovery>();
    let (weak, o) = (app.as_weak(), owner.clone());
    ui.on_show(move |scope| {
        let app = weak.unwrap();
        if allowed(&app) && !app.global::<Discovery>().get_saving() {
            o.scope.replace(scope.to_string());
            o.start(&app);
        }
    });
    let (weak, o) = (app.as_weak(), owner.clone());
    ui.on_run(move |op, index| o.run(&weak.unwrap(), &op, index as usize));
    ui.on_matching(|names, query| model(crate::find::name_hits(names.iter(), &query)));
    let weak = app.as_weak();
    ui.on_close(move || {
        let app = weak.unwrap();
        owner.reset(&app);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discovery_late_results_keep_the_open_draft_and_require_review() {
        let inbox =
            json!({"seeds":[{"seriesId":"series","tag":"tag","assetId":"first","score":1.0}]});
        let mut state = State {
            catalog: Catalog::merge(&inbox, &Value::Null, ""),
            ..Default::default()
        };
        state.drafts.entry(0).or_default().name = Some("작성 중".into());
        let scan = json!({"groups":[{"seriesId":"series","images":[{"assetId":"first"},{"assetId":"later"}]}]});
        state.absorb(Catalog::merge(&inbox, &scan, ""));
        assert_eq!(
            state.drafts[&state.current].name.as_deref(),
            Some("작성 중")
        );
        assert!(state.catalog.groups[state.current].review.contains("later"));
    }
}
