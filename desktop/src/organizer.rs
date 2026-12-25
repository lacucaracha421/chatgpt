//! On-demand organizer. Keep suggestions and decision identities off the widget
//! model; the visible row is always backed by the original editor snapshot.
use crate::{home_notes::Editor, OrganizeOption, Organizer, ProposalCard, ReviewSection, Trial};
mod overview;
#[cfg(feature = "home-account")]
pub(crate) use overview::ReviewCache;
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::{Cell, RefCell},
    collections::{HashSet, VecDeque},
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

type Result<T> = std::result::Result<T, &'static str>;
type Pixels = SharedPixelBuffer<Rgb8Pixel>;
type Lease = Rc<RefCell<Option<Arc<Editor>>>>;
const STALE: &str = "목록 변경 · 새로고침 필요";

#[derive(Default)]
struct State {
    mode: String,
    overview: Option<overview::Index>,
    warning: String,
    review_source: Option<Arc<Vec<Value>>>,
    verification: bool,
    folded: bool,
    scope: String,
    target_scope: String,
    queue: VecDeque<Value>,
    upcoming: VecDeque<Value>,
    history: Vec<Value>,
    held: HashSet<String>,
    revisit: Option<usize>,
    transition: bool,
    child_name: String,
    options: Vec<Value>,
    preview: Value,
    tag: String,
    series_name: String,
    photo: usize,
    include_outside: bool,
    excluded: HashSet<String>,
    groups: Vec<Value>,
    group: Value,
    link_tag: bool,
    check: Value,
    message: String,
    changed: bool,
    progress: Value,
    suggest_raw: Vec<Value>,
    suggest_count: i32,
    ignored_count: i32,
    undo_hidden_tag: String,
    suggest_sort: String,
    suggest_view: String,
    suggest_series_filter: String,
    return_to_preview: bool,
}
#[derive(Default)]
struct Images {
    reuse_main: bool,
    main: Option<Pixels>,
    refs: Vec<Pixels>,
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
pub(crate) fn load(root: &Path, id: &str, original: bool) -> Option<Pixels> {
    let asset = crate::library::refresh(root, id).ok().flatten()?;
    let source = crate::layout::Images::catalog(vec![asset]);
    if original {
        if let Ok(data) = crate::loader::decode(None, &source, 0, true) {
            return Some(data);
        }
    }
    crate::loader::decode(None, &source, 0, false).ok()
}
#[cfg(feature = "home-account")]
fn group_options(root: &Path, series: &str) -> Result<Vec<Value>> {
    let (db, _guards) = crate::library::account_connection(root).ok_or(STALE)?;
    let mut query=db.prepare("SELECT id,name,revision FROM character_groups WHERE series_id=?1 ORDER BY position IS NULL, position, name, id").map_err(|_|STALE)?;
    let rows=query.query_map([series],|r|Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"revision":r.get::<_,i64>(2)?}))).map_err(|_|STALE)?;
    let mut groups = vec![json!({"name":"그룹 없음"})];
    for row in rows {
        groups.push(row.map_err(|_| STALE)?);
    }
    Ok(groups)
}
/// Character id to its group's id and name, for one series.
#[cfg(feature = "home-account")]
pub(crate) fn target_groups(
    db: &rusqlite::Connection,
    series: &str,
) -> rusqlite::Result<std::collections::HashMap<String, (String, String)>> {
    db.prepare(
        "SELECT m.target_id,g.id,g.name FROM character_group_members m
         JOIN character_groups g ON g.id=m.group_id WHERE g.series_id=?1",
    )?
    .query_map([series], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
    .collect()
}
#[cfg(feature = "home-account")]
fn review_series(root: &Path) -> Result<Vec<(String, String)>> {
    let (db, _guards) = crate::library::account_connection(root).ok_or(STALE)?;
    let mut query = db
        .prepare(
            "SELECT c.id,c.name FROM character_series s
             JOIN classification_entries c ON c.id=s.classification_id
             WHERE NOT EXISTS (SELECT 1 FROM classification_containers WHERE classification_id=c.id)
             ORDER BY c.name COLLATE NOCASE,c.id",
        )
        .map_err(|_| STALE)?;
    let rows = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(|_| STALE)?;
    rows.collect::<rusqlite::Result<_>>().map_err(|_| STALE)
}

#[cfg(feature = "home-account")]
fn attach_review_picker(app: &Trial, root: Option<PathBuf>) {
    let review = app.global::<Organizer>();
    let weak = app.as_weak();
    review.on_review_list(move || {
        let app = weak.unwrap();
        let ui = app.global::<Organizer>();
        ui.set_review_open(true);
        ui.set_review_folders(Default::default());
        ui.set_review_note(Default::default());
        let weak = app.as_weak();
        let root = root.clone();
        // The review dialog can already own the library writer. This
        // picker needs only the registered series, without asset counts.
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send(root.as_deref().ok_or(STALE).and_then(review_series));
        });
        slint::spawn_local(async move {
            let result = rx.await.unwrap_or(Err(STALE));
            let Some(app) = weak.upgrade() else { return };
            let ui = app.global::<Organizer>();
            if app.get_private_mode() || !ui.get_review_open() {
                return;
            }
            match result {
                Ok(rows) => {
                    let folders: Vec<_> = rows
                        .into_iter()
                        .map(|(id, name)| OrganizeOption {
                            name: name.into(),
                            detail: id.into(),
                        })
                        .collect();
                    if folders.is_empty() {
                        ui.set_review_note("등록된 시리즈 없음".into());
                    }
                    ui.set_review_folders(ModelRc::new(VecModel::from(folders)));
                }
                Err(msg) => ui.set_review_note(msg.into()),
            }
        })
        .unwrap();
    });
    let weak = app.as_weak();
    review.on_review_at(move |id, name| {
        let app = weak.unwrap();
        if app.get_private_mode() || app.get_safe_only() || app.get_loading() {
            return;
        }
        app.global::<Organizer>().invoke_dismiss();
        let ui = app.global::<crate::Similarity>();
        ui.set_series_filter(id);
        ui.set_scope_name(name);
        app.invoke_show_cleanup(1);
    });
}

fn decision_name(row: &Value) -> &'static str {
    match text(row, "decision") {
        "accepted" => "맞음",
        "accepted_wrong_region" => "위치만 틀림",
        "classification_excluded" => "분류 제외",
        "rejected" => "아님",
        _ => "",
    }
}
impl State {
    fn review_row(&self) -> Option<&Value> {
        self.revisit
            .and_then(|i| self.history.get(i))
            .or_else(|| self.queue.front())
            .or_else(|| self.upcoming.front())
    }

    fn undo_index(&self) -> Option<usize> {
        let i = self.revisit.or_else(|| self.history.len().checked_sub(1))?;
        (!self.history[i]["sequence"].is_null()).then_some(i)
    }

    fn character_count(&self) -> usize {
        let rows = if self.queue.is_empty() {
            &self.upcoming
        } else {
            &self.queue
        };
        rows.front().map_or(0, |first| {
            rows.iter()
                .filter(|v| v["target"] == first["target"])
                .count()
        })
    }

    fn in_scope(&self, row: &Value) -> bool {
        if self.target_scope.is_empty() {
            self.scope.is_empty() || text(row, "series") == self.scope
        } else {
            text(row, "target") == self.target_scope
        }
    }

    #[cfg(feature = "home-account")]
    fn pending(&self, rows: &[Value], inside: bool) -> VecDeque<Value> {
        let done = self
            .history
            .iter()
            .map(|r| (text(r, "target"), text(r, "id")))
            .collect::<HashSet<_>>();
        rows.iter()
            .filter(|r| {
                (r["rank"] == 3) == self.folded
                    && self.in_scope(r) == inside
                    && !self.held.contains(text(r, "id"))
                    && !done.contains(&(text(r, "target"), text(r, "id")))
            })
            .cloned()
            .collect()
    }

    // Continue with one character. Prefer this series if it still has work,
    // otherwise start with the busiest character in the busiest series.
    // Keep it out of the active count until Enter explicitly changes scope.
    #[cfg(feature = "home-account")]
    fn propose_series(&mut self, rows: &[Value]) -> Result<()> {
        let mut rows = self.pending(rows, false);
        let mut counts = std::collections::HashMap::new();
        for row in &rows {
            let series = text(row, "series");
            if !series.is_empty() {
                *counts.entry(series).or_insert(0usize) += 1;
            }
        }
        let Some(series) = rows
            .iter()
            .map(|r| text(r, "series"))
            .filter(|id| counts.contains_key(id))
            .max_by_key(|id| (*id == self.scope, counts[id]))
            .map(str::to_owned)
        else {
            return Ok(());
        };
        rows.retain(|row| text(row, "series") == series);
        let mut targets = std::collections::HashMap::new();
        for row in &rows {
            *targets
                .entry(text(row, "target").to_owned())
                .or_insert(0usize) += 1;
        }
        rows.make_contiguous().sort_by(|a, b| {
            targets[text(b, "target")]
                .cmp(&targets[text(a, "target")])
                .then_with(|| text(a, "name").cmp(text(b, "name")))
                .then_with(|| text(a, "target").cmp(text(b, "target")))
        });
        if let Some(first) = rows.front() {
            let target = first["target"].clone();
            rows.retain(|row| row["target"] == target);
        }
        self.upcoming = rows;
        self.transition = true;
        Ok(())
    }

    #[cfg(feature = "home-account")]
    fn regroup(&mut self) {
        // Keep first appearance and rank order, with one contiguous group per photo.
        let mut order = std::collections::HashMap::new();
        self.queue.make_contiguous().sort_by_cached_key(|v| {
            let next = order.len();
            *order.entry(text(v, "id").to_owned()).or_insert(next)
        });
    }

    fn photos(&self) -> &[Value] {
        let items = self.preview["images"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if self.include_outside {
            items
        } else {
            &items[..items.partition_point(|v| v["insideSeries"] == true)]
        }
    }
    fn selected(&self) -> bool {
        self.preview["refs"].as_array().is_some_and(|r| {
            self.photos()
                .get(self.photo)
                .is_some_and(|p| r.contains(&p["assetId"]))
        })
    }
    fn images(&self, root: &Path) -> Images {
        let mut images = Images::default();
        if self.mode == "preview" {
            if let Some(p) = self.photos().get(self.photo) {
                images.main = load(root, text(p, "assetId"), true);
            }
        }
        images
    }
    #[cfg(feature = "home-account")]
    fn registration(&self, name: &str) -> Value {
        let p = &self.preview;
        json!({"tag":self.tag,"seriesId":p["series"],"previewToken":p["previewToken"],
            "referenceIds":p["refs"],"displayName":name.trim(),"linkTag":self.link_tag,
            "includeOutside":self.include_outside,"excludedAssetIds":self.excluded,
            "groupId":self.group["id"],"expectedGroupRevision":self.group["revision"]})
    }
    #[cfg(feature = "home-account")]
    fn step(
        &mut self,
        root: &Path,
        editor: &Editor,
        op: &str,
        index: i32,
        name: String,
    ) -> Result<()> {
        let call = |action: &str, request: &Value| editor.inner.organizer(action, request);
        let current = |list: &[Value]| list.get(index as usize).cloned().ok_or(STALE);
        self.message.clear();
        if self.mode == "preview"
            && matches!(op, "reference" | "portrait" | "inspect" | "omit")
            && index >= 0
        {
            self.photos().get(index as usize).ok_or(STALE)?;
            self.photo = index as usize;
        }
        match op {
            "overview" | "refresh-overview" => {
                let (rows, warning) = editor.reviews.read(editor, op == "refresh-overview")?;
                let suggest_count = call("suggest", &json!({"series": self.scope}))
                    .ok()
                    .and_then(|v| v.as_array().map(Vec::len))
                    .unwrap_or(0) as i32;
                let ignored_count = call("ignored", &json!({"series": self.scope}))
                    .ok()
                    .and_then(|v| v.as_array().map(Vec::len))
                    .unwrap_or(0) as i32;
                let mut next = State {
                    mode: "overview".into(),
                    warning,
                    changed: self.changed,
                    suggest_count,
                    ignored_count,
                    suggest_sort: if self.suggest_sort.is_empty() {
                        "count".into()
                    } else {
                        self.suggest_sort.clone()
                    },
                    suggest_view: if self.suggest_view.is_empty() {
                        "cards".into()
                    } else {
                        self.suggest_view.clone()
                    },
                    ..Default::default()
                };
                next.overview = Some(overview::Index::new(rows.iter()));
                *self = next;
            }
            "confirm" | "refresh-confirm" | "begin" | "character" | "verification" => {
                let verification =
                    op == "verification" || (op == "refresh-confirm" && self.verification);
                let (rows, warning) = if verification {
                    let Value::Array(rows) = call("verification", &json!({"series":self.scope}))?
                    else {
                        return Err(STALE);
                    };
                    (Arc::new(rows), String::new())
                } else {
                    let series = if self.overview.is_some() {
                        ""
                    } else {
                        &self.scope
                    };
                    editor
                        .reviews
                        .for_series(editor, series, op == "refresh-confirm")?
                };
                self.warning = warning;
                if op == "begin" || op == "character" {
                    let entry = self.overview.as_ref().ok_or(STALE)?;
                    self.scope.clear();
                    self.target_scope.clear();
                    if index >= 0 {
                        let tile = entry.tiles.get(index as usize).ok_or(STALE)?;
                        self.scope.clone_from(&tile.series);
                        if op == "character" {
                            self.target_scope.clone_from(&tile.target);
                        }
                        self.folded = tile.folded;
                    }
                }
                self.verification = verification;
                self.queue = self.pending(&rows, true);
                self.review_source = (self.overview.is_some() && !verification).then_some(rows);
                self.upcoming.clear();
                self.regroup();
                self.transition = false;
                self.mode = "confirm".into();
                self.revisit = None;
            }
            "history" => {
                self.revisit = None;
                self.mode = "history".into();
            }
            "revisit" => {
                let i = self
                    .history
                    .len()
                    .checked_sub(usize::try_from(index).map_err(|_| STALE)? + 1)
                    .ok_or(STALE)?;
                self.revisit = Some(i);
                self.mode = "revisit".into();
            }
            "resume-review" => {
                self.mode = "confirm".into();
                self.revisit = None;
            }
            "continue" if self.transition => {
                if self.queue.is_empty() {
                    let next = self.upcoming.front().ok_or(STALE)?;
                    self.scope = text(next, "series").to_owned();
                    self.target_scope = text(next, "target").to_owned();
                    self.queue = std::mem::take(&mut self.upcoming);
                }
                self.transition = false;
            }
            "person" if self.mode == "confirm" && !self.transition => {
                let i = usize::try_from(index).map_err(|_| STALE)?;
                if self.queue.get(i).ok_or(STALE)?["id"] != self.queue[0]["id"] {
                    return Err(STALE);
                }
                self.queue.swap(0, i);
            }
            "skip" if self.mode == "confirm" && !self.transition => {
                let id = text(self.queue.front().ok_or(STALE)?, "id").to_owned();
                while self.queue.front().is_some_and(|row| text(row, "id") == id) {
                    self.queue.pop_front();
                }
                self.held.insert(id);
            }
            "undo" => {
                let i = self.undo_index().ok_or(STALE)?;
                call(op, &self.history[i])?;
                let old = self.history.remove(i);
                self.held.remove(text(&old, "id"));
                self.upcoming.clear();
                if !self.in_scope(&old) {
                    self.scope = text(&old, "series").to_owned();
                    self.target_scope = text(&old, "target").to_owned();
                    self.queue.clear();
                }
                self.queue.push_front(old);
                self.regroup();
                self.revisit = None;
                self.mode = "confirm".into();
                self.transition = false;
                self.changed = true;
            }
            "accepted" | "rejected" | "accepted_wrong_region"
                if self.mode == "confirm" && !self.transition =>
            {
                let seq = call(op, self.queue.front().ok_or(STALE)?)?;
                let mut row = self.queue.pop_front().ok_or(STALE)?;
                if seq.is_null() {
                    self.message = "시리즈 이동이나 기존 판정은 되돌릴 수 없습니다.".into();
                }
                row["sequence"] = seq;
                row["decision"] = op.into();
                self.history.push(row);
                self.changed = true;
            }
            "suggest" | "ignored" | "series" | "pick" | "ignore" | "restore" | "undo-ignore"
            | "review-proposal" | "pick-series" | "sort-suggest" | "view-suggest"
            | "filter-series" => {
                if op == "sort-suggest" {
                    self.suggest_sort = if self.suggest_sort == "inside" {
                        "count".into()
                    } else {
                        "inside".into()
                    };
                    return Ok(());
                }
                if op == "view-suggest" {
                    self.suggest_view = if index == 1 {
                        "list".into()
                    } else {
                        "cards".into()
                    };
                    return Ok(());
                }
                if op == "filter-series" {
                    if index < 0 {
                        self.suggest_series_filter.clear();
                    } else {
                        let groups = self.suggest_series_list();
                        if let Some((sid, _, _)) = groups.get(index as usize) {
                            self.suggest_series_filter = sid.clone();
                        }
                    }
                    return Ok(());
                }
                if op == "undo-ignore" {
                    if !self.undo_hidden_tag.is_empty() {
                        let tag = std::mem::take(&mut self.undo_hidden_tag);
                        call("restore", &json!({"tag": tag}))?;
                        self.changed = true;
                        let srows = call("suggest", &json!({"series": self.scope}))?;
                        self.suggest_raw = serde_json::from_value(srows).map_err(|_| STALE)?;
                        self.suggest_count = self.suggest_raw.len() as i32;
                        self.ignored_count = call("ignored", &json!({"series": self.scope}))
                            .ok()
                            .and_then(|v| v.as_array().map(Vec::len))
                            .unwrap_or(0) as i32;
                        if self.mode == "suggest" {
                            self.options = self.filtered_proposals();
                        }
                    }
                    return Ok(());
                }
                if op == "ignore" {
                    let row = current(&self.filtered_proposals())?;
                    let tag = text(&row, "id").to_owned();
                    call("ignore", &json!({"tag": tag}))?;
                    self.undo_hidden_tag = tag.clone();
                    self.suggest_raw.retain(|r| text(r, "id") != tag);
                    self.suggest_count = self.suggest_raw.len() as i32;
                    self.ignored_count += 1;
                    self.options = self.filtered_proposals();
                    self.changed = true;
                    return Ok(());
                }
                if op == "restore" {
                    let row = current(&self.options)?;
                    let tag = text(&row, "id").to_owned();
                    call("restore", &json!({"tag": tag}))?;
                    self.options.remove(index as usize);
                    self.ignored_count = self.options.len() as i32;
                    self.suggest_count += 1;
                    if self.undo_hidden_tag == tag {
                        self.undo_hidden_tag.clear();
                    }
                    self.changed = true;
                    return Ok(());
                }
                if op == "pick-series" {
                    self.return_to_preview = true;
                    let rows = call("series", &json!({"series": self.scope}))?;
                    self.options = serde_json::from_value(rows).map_err(|_| STALE)?;
                    self.mode = "pick".into();
                    return Ok(());
                }
                if op == "review-proposal" {
                    let row = current(&self.filtered_proposals())?;
                    self.tag = text(&row, "id").to_owned();
                    let sid = text(&row, "series").to_owned();
                    let sname = text(&row, "seriesName").to_owned();
                    if !sid.is_empty() {
                        let series_rows = call("series", &json!({"series": self.scope}))?;
                        let list: Vec<Value> =
                            serde_json::from_value(series_rows).map_err(|_| STALE)?;
                        if let Some(pos) = list.iter().position(|s| text(s, "id") == sid) {
                            self.options = list;
                            self.return_to_preview = false;
                            return self.step(root, editor, "preview", pos as i32, name);
                        }
                        if !sname.is_empty() {
                            self.options = vec![json!({"id": sid, "name": sname})];
                            self.return_to_preview = false;
                            return self.step(root, editor, "preview", 0, name);
                        }
                    }
                    let rows = call("series", &json!({"series": self.scope}))?;
                    self.options = serde_json::from_value(rows).map_err(|_| STALE)?;
                    self.mode = "pick".into();
                    return Ok(());
                }
                let mut next = op;
                if op == "pick" {
                    self.tag = text(&current(&self.options)?, "id").to_owned();
                    next = "series";
                }
                let rows = call(next, &json!({"series": self.scope}))?;
                let parsed: Vec<Value> = serde_json::from_value(rows).map_err(|_| STALE)?;
                if op == "suggest" {
                    self.suggest_raw = parsed;
                    self.suggest_count = self.suggest_raw.len() as i32;
                    self.ignored_count = call("ignored", &json!({"series": self.scope}))
                        .ok()
                        .and_then(|v| v.as_array().map(Vec::len))
                        .unwrap_or(0) as i32;
                    if self.suggest_sort.is_empty() {
                        self.suggest_sort = "count".into();
                    }
                    if self.suggest_view.is_empty() {
                        self.suggest_view = "cards".into();
                    }
                    self.options = self.filtered_proposals();
                } else {
                    if op == "ignored" {
                        self.ignored_count = parsed.len() as i32;
                    }
                    self.options = parsed;
                }
                self.mode = op.into();
            }
            "preview" => {
                let row = current(&self.options)?;
                let mut preview = call(op, &json!({"tag":self.tag,"series":row["id"]}))?;
                preview["images"]
                    .as_array_mut()
                    .ok_or(STALE)?
                    .sort_by_key(|item| item["insideSeries"] != true);
                self.groups = group_options(root, text(&row, "id"))?;
                self.group = Value::Null;
                self.include_outside = true;
                self.excluded.clear();
                self.link_tag = true;
                self.series_name = text(&row, "name").to_owned();
                self.photo = 0;
                self.preview = preview;
                self.mode = op.into();
            }
            "inspect" if self.mode == "preview" => {}
            "previous" | "next" => {
                let n = self.photos().len().max(1);
                self.photo = if op == "next" {
                    (self.photo + 1) % n
                } else {
                    (self.photo + n - 1) % n
                };
            }
            "outside" => {
                self.include_outside = !self.include_outside;
                if !self.include_outside {
                    let inside = self
                        .photos()
                        .iter()
                        .map(|v| text(v, "assetId").to_owned())
                        .collect::<HashSet<_>>();
                    self.excluded.retain(|v| inside.contains(v));
                    self.preview["refs"]
                        .as_array_mut()
                        .ok_or(STALE)?
                        .retain(|v| inside.contains(v.as_str().unwrap_or_default()));
                    self.photo = self.photo.min(inside.len().saturating_sub(1));
                }
            }
            "omit" => {
                let id = text(self.photos().get(self.photo).ok_or(STALE)?, "assetId").to_owned();
                if !self.excluded.remove(&id) {
                    self.preview["refs"]
                        .as_array_mut()
                        .ok_or(STALE)?
                        .retain(|v| v.as_str() != Some(id.as_str()));
                    self.excluded.insert(id);
                }
            }
            "tag" => self.link_tag = !self.link_tag,
            "group" => {
                self.group = current(&self.groups)?;
                self.mode = "preview".into();
            }
            "reference" | "portrait" => {
                let id = self.photos().get(self.photo).ok_or(STALE)?["assetId"].clone();
                let refs = self.preview["refs"].as_array_mut().ok_or(STALE)?;
                // The suggestion writer uses the first reference as the portrait.
                if op == "portrait" {
                    if !refs.contains(&id) && refs.len() >= 8 {
                        return Err("레퍼런스는 최대 8장까지 지정 가능");
                    }
                    self.excluded.remove(id.as_str().ok_or(STALE)?);
                    refs.retain(|v| *v != id);
                    refs.insert(0, id);
                } else if refs.contains(&id) {
                    refs.retain(|v| *v != id);
                } else if refs.len() < 8 {
                    self.excluded.remove(id.as_str().ok_or(STALE)?);
                    refs.push(id);
                } else {
                    return Err("레퍼런스는 최대 8장까지 지정 가능");
                }
            }
            "groups" => self.mode = op.into(),
            "targets" => {
                // The group picked for the new character says where to look first.
                let (db, _guards) = crate::library::account_connection(root).ok_or(STALE)?;
                let groups =
                    target_groups(&db, text(&self.preview, "series")).map_err(|_| STALE)?;
                let chosen = self.group["id"].as_str();
                let rows = self.preview["targets"].as_array_mut().ok_or(STALE)?;
                for (i, row) in rows.iter_mut().enumerate() {
                    let group = groups.get(text(row, "id"));
                    let first = chosen.is_some() && group.map(|g| g.0.as_str()) == chosen;
                    let name = group.map_or("", |g| g.1.as_str());
                    row["detail"] = json!(name);
                    row["first"] = json!(first);
                    if row["order"].is_null() {
                        row["order"] = json!(i);
                    }
                }
                rows.sort_by_key(|row| (row["first"] != true, row["order"].as_u64()));
                self.mode = op.into();
            }
            "cancel-picker" => self.mode = "preview".into(),
            "create-child" if self.mode == "children" => {
                let id = editor.inner.create_child_series(
                    text(&self.preview, "series"),
                    &self.series_name,
                    self.child_name.trim(),
                )?;
                self.changed = true;
                self.child_name.clear();
                self.step(root, editor, "choose-series", -1, name.clone())?;
                let i = self
                    .options
                    .iter()
                    .position(|v| text(v, "id") == id)
                    .ok_or(STALE)?;
                return self.step(root, editor, "preview", i as i32, name);
            }
            "choose-series" => {
                self.child_name.clear();
                let parent = text(&self.preview, "series");
                let (db, _guards) = crate::library::account_connection(root).ok_or(STALE)?;
                let mut query = db
                    .prepare(
                        "SELECT e.id,e.name FROM classification_entries e
                     JOIN character_series s ON s.classification_id=e.id
                     WHERE e.parent_id=?1 AND NOT EXISTS (
                         SELECT 1 FROM classification_containers c WHERE c.classification_id=e.id
                     ) ORDER BY e.name COLLATE NOCASE,e.id",
                    )
                    .map_err(|_| STALE)?;
                let rows = query
                    .query_map([parent], |row| {
                        let id: String = row.get(0)?;
                        let name: String = row.get(1)?;
                        Ok(json!({"id":id,"name":name}))
                    })
                    .map_err(|_| STALE)?;
                self.options = rows.collect::<rusqlite::Result<_>>().map_err(|_| STALE)?;
                self.mode = "children".into();
            }
            "merge" | "register" | "approve" | "current-only" => {
                let p = &self.preview;
                let request = if op == "merge" {
                    let target = current(p["targets"].as_array().ok_or(STALE)?)?;
                    json!({"tag":self.tag,"previewToken":p["previewToken"],"linkTag":self.link_tag,
                        "targetId":target["id"],"expectedFingerprint":target["fingerprint"]})
                } else {
                    let mut request = self.registration(&name);
                    if op == "register" {
                        // Read again at submit, even after a successful preview.
                        self.check = call("scope", &request)?;
                        let n = self.check["imageCount"].as_u64().unwrap_or(0);
                        if n > 0 && (self.check["otherSeries"] == true || n >= 1000) {
                            self.mode = "scope".into();
                            return Ok(());
                        }
                    } else if self.mode == "scope" {
                        request["confirmedScope"] = self.check.clone();
                        request["includeNested"] = json!(op == "approve");
                    } else {
                        return Err(STALE);
                    }
                    request
                };
                let count = call(if op == "merge" { "merge" } else { "register" }, &request)?;
                self.changed = true;
                self.mode = "suggest".into();
                self.preview = Value::Null;
                self.options.clear();
                self.message = format!("{} 등록 완료   ·   확인할 이미지 {}장", self.tag, count);
                let rows = call("suggest", &json!({"series":self.scope}))?;
                self.suggest_raw = serde_json::from_value(rows).map_err(|_| STALE)?;
                self.suggest_count = self.suggest_raw.len() as i32;
                self.options = self.filtered_proposals();
            }
            "status" | "pause" | "resume" | "start" => {
                let progress = call(op, &Value::Null)?;
                if op != "status"
                    || (!self.progress.is_null()
                        && self.progress["confirmed"] != progress["confirmed"])
                {
                    self.changed = true;
                }
                self.progress = progress;
                self.mode = "status".into();
            }
            _ => return Err(STALE),
        }
        if self.mode == "preview"
            && matches!(
                op,
                "preview" | "reference" | "portrait" | "outside" | "omit" | "cancel-picker"
            )
        {
            self.check = Value::Null;
            self.check = call("scope", &self.registration(&name))?;
        }
        if self.mode == "confirm"
            && self.queue.is_empty()
            && self.overview.is_none()
            && !self.scope.is_empty()
            && self.history.iter().any(|r| self.in_scope(r))
            && matches!(
                op,
                "refresh-confirm" | "accepted" | "rejected" | "accepted_wrong_region"
            )
        {
            match editor.reviews.read(editor, false) {
                Ok((rows, warning)) => {
                    self.warning = warning;
                    self.propose_series(&rows)?;
                }
                Err(message) => self.warning = message.into(),
            }
        }
        if self.mode == "confirm" && !self.transition {
            if let Some(row) = self.queue.front_mut() {
                row["outside"] = call("outside", row)?;
            }
        }
        Ok(())
    }

    fn suggest_series_list(&self) -> Vec<(String, String, i32)> {
        let mut map = std::collections::BTreeMap::<(String, String), i32>::new();
        for r in &self.suggest_raw {
            let sid = text(r, "series").to_owned();
            let sname = {
                let s = text(r, "seriesName");
                if s.is_empty() {
                    "미지정".to_owned()
                } else {
                    s.to_owned()
                }
            };
            *map.entry((sid, sname)).or_insert(0) += 1;
        }
        let mut out: Vec<_> = map.into_iter().map(|((id, n), c)| (id, n, c)).collect();
        out.sort_by(|a, b| b.2.cmp(&a.2).then(a.1.cmp(&b.1)));
        out
    }
    fn filtered_proposals(&self) -> Vec<Value> {
        let mut out: Vec<Value> = self
            .suggest_raw
            .iter()
            .filter(|r| {
                self.suggest_series_filter.is_empty()
                    || text(r, "series") == self.suggest_series_filter
            })
            .cloned()
            .collect();
        if self.suggest_sort == "inside" {
            out.sort_by(|a, b| {
                b["insideCount"]
                    .as_i64()
                    .unwrap_or(0)
                    .cmp(&a["insideCount"].as_i64().unwrap_or(0))
                    .then(
                        b["count"]
                            .as_i64()
                            .unwrap_or(0)
                            .cmp(&a["count"].as_i64().unwrap_or(0)),
                    )
            });
        } else {
            out.sort_by(|a, b| {
                b["count"]
                    .as_i64()
                    .unwrap_or(0)
                    .cmp(&a["count"].as_i64().unwrap_or(0))
                    .then(text(a, "id").cmp(text(b, "id")))
            });
        }
        out
    }
    fn present(&self, app: &Trial, images: Images) {
        let ui = app.global::<Organizer>();
        ui.set_suggest_count(self.suggest_count);
        ui.set_ignored_count(self.ignored_count);
        ui.set_undo_hidden_tag(self.undo_hidden_tag.as_str().into());
        ui.set_suggest_sort(if self.suggest_sort.is_empty() {
            "count".into()
        } else {
            self.suggest_sort.as_str().into()
        });
        ui.set_suggest_view(if self.suggest_view.is_empty() {
            "cards".into()
        } else {
            self.suggest_view.as_str().into()
        });
        let sgroups = self.suggest_series_list();
        ui.set_suggest_series_index(if self.suggest_series_filter.is_empty() {
            -1
        } else {
            sgroups
                .iter()
                .position(|(id, _, _)| id == &self.suggest_series_filter)
                .map_or(-1, |i| i as i32)
        });
        ui.set_suggest_series(ModelRc::new(VecModel::from(
            sgroups
                .into_iter()
                .map(|(_, name, count)| OrganizeOption {
                    name: name.into(),
                    detail: count.to_string().into(),
                })
                .collect::<Vec<_>>(),
        )));
        let row = self.review_row().unwrap_or(&Value::Null);
        ui.set_warning(self.warning.as_str().into());
        ui.set_from_home(self.overview.is_some());
        ui.set_child_name(self.child_name.as_str().into());
        ui.set_history_count(self.history.len() as i32);
        ui.set_transition(self.transition && self.mode == "confirm");
        ui.set_character_count(self.character_count() as i32);
        ui.set_people(ModelRc::new(VecModel::from(
            self.queue
                .iter()
                .take_while(|v| v["id"] == row["id"])
                .map(|v| format!("{}  ›  {}", text(v, "seriesName"), text(v, "name")).into())
                .collect::<Vec<slint::SharedString>>(),
        )));
        ui.set_held(self.held.len() as i32);
        ui.set_same_image(
            self.history
                .iter()
                .filter(|v| v["id"] == row["id"] && v["target"] != row["target"])
                .map(|v| format!("{} {}", text(v, "name"), decision_name(v)))
                .collect::<Vec<_>>()
                .join(", ")
                .into(),
        );
        let mut accepted = 0;
        let mut rejected = 0;
        for item in self.history.iter().filter(|r| self.in_scope(r)) {
            match text(item, "decision") {
                "rejected" => rejected += 1,
                _ => accepted += 1,
            }
        }
        ui.set_tally(format!("맞음 {accepted}   ·   아님 {rejected}").into());
        let item = self.photos().get(self.photo).unwrap_or(&Value::Null);
        let options = if self.mode == "groups" {
            &self.groups[..]
        } else if self.mode == "targets" {
            self.preview["targets"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
        } else {
            &self.options[..]
        };
        let preview = self.mode == "preview";
        if (preview || self.mode == "targets") && ui.get_mode() == "pick" {
            ui.set_name(crate::promotion::tag_name(&self.tag).0.into());
        }
        ui.set_mode(self.mode.as_str().into());
        ui.set_options(ModelRc::new(VecModel::from(if self.mode == "history" {
            self.history
                .iter()
                .rev()
                .enumerate()
                .map(|(i, v)| OrganizeOption {
                    name: format!(
                        "{}   ·   {}   {}",
                        self.history.len() - i,
                        text(v, "seriesName"),
                        text(v, "name")
                    )
                    .into(),
                    detail: format!(
                        "{}{}",
                        decision_name(v),
                        if v["sequence"].is_null() {
                            "   ·   되돌리기 불가"
                        } else {
                            ""
                        }
                    )
                    .into(),
                })
                .collect::<Vec<_>>()
        } else {
            options
                .iter()
                .map(|v| OrganizeOption {
                    name: text(v, "name").into(),
                    detail: text(v, "detail").into(),
                })
                .collect::<Vec<_>>()
        })));
        ui.set_count(if preview {
            self.photos().len()
        } else {
            self.queue
                .iter()
                .map(|v| text(v, "id"))
                .collect::<HashSet<_>>()
                .len()
        } as i32);
        ui.set_undo(self.undo_index().is_some());
        ui.set_position(if self.photos().is_empty() {
            0
        } else {
            self.photo as i32 + 1
        });
        ui.set_omitted(self.excluded.contains(text(item, "assetId")));
        ui.set_outside(self.include_outside);
        ui.set_link_tag(self.link_tag);
        ui.set_has_groups(self.groups.len() > 1);
        ui.set_group(self.group["name"].as_str().unwrap_or("그룹 없음").into());
        ui.set_target(
            if preview {
                format!("{}   ·   {}", self.series_name, self.tag)
            } else {
                let series = text(row, "seriesName");
                if series.is_empty() {
                    text(row, "name").to_owned()
                } else {
                    format!("{series}  ›  {}", text(row, "name"))
                }
            }
            .into(),
        );
        ui.set_detail(
            if preview {
                let inside = if item.is_null() {
                    "폴더 안 이미지 없음"
                } else if item["insideSeries"] == true {
                    "시리즈 안"
                } else {
                    "외부 · 레퍼런스 선택 시 시리즈로 이동"
                };
                format!(
                    "{}   ·   레퍼런스 {}장   ·   제외 {}장",
                    inside,
                    self.preview["refs"].as_array().map_or(0, Vec::len),
                    self.excluded.len()
                )
            } else if self.revisit.is_some() {
                decision_name(row).into()
            } else {
                match row["rank"].as_i64() {
                    Some(0) => "인식 추천",
                    Some(1) => "태그 추천",
                    Some(2) => "다시 확인",
                    Some(3) => "추가 후보",
                    _ => "",
                }
                .to_owned()
            }
            .into(),
        );
        let note = if self.revisit.is_some() {
            if self.undo_index().is_some() {
                "판정을 되돌리면 이 이미지부터 다시 확인합니다."
            } else {
                "이 판정은 되돌릴 수 없습니다."
            }
            .to_owned()
        } else if self.mode == "history" || self.transition {
            String::new()
        } else if self.mode == "targets" {
            "태그 후보 전체를 연결합니다. 새 캐릭터의 그룹, 레퍼런스, 제외 설정은 적용되지 않습니다."
                .to_owned()
        } else if preview {
            let refs = self.preview["refs"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            let moving = self
                .photos()
                .iter()
                .filter(|v| v["insideSeries"] != true && refs.contains(&v["assetId"]))
                .count();
            let remaining = self
                .photos()
                .len()
                .saturating_sub(refs.len() + self.excluded.len());
            if moving > 0 {
                format!("등록하면 외부 레퍼런스 {moving}장이 시리즈로 이동합니다.   ·   확인 대상 {remaining}장")
            } else {
                format!("확인 대상 {remaining}장")
            }
        } else {
            self.message.clone()
        };
        ui.set_note(note.into());
        ui.set_moves_series(row["outside"] == true);
        ui.set_recheck(self.check["imageCount"].as_i64().unwrap_or(0) as i32);
        ui.set_nested(self.check["otherSeries"] == true);
        ui.set_nested_count(self.check["nestedCount"].as_i64().unwrap_or(0) as i32);
        ui.set_series_name(self.series_name.as_str().into());
        ui.set_selected(self.selected());
        if !images.reuse_main {
            ui.set_main(images.main.map(Image::from_rgb8).unwrap_or_default());
        }
        ui.set_refs(ModelRc::new(VecModel::from(
            images
                .refs
                .into_iter()
                .map(Image::from_rgb8)
                .collect::<Vec<_>>(),
        )));
        let crop = |i: usize| row["crop"][i].as_f64().unwrap_or_default().clamp(0., 1.) as f32;
        ui.set_x1(crop(0));
        ui.set_y1(crop(1));
        ui.set_x2(crop(2));
        ui.set_y2(crop(3));
        let p = &self.progress;
        ui.set_running(p["running"] == true);
        // The desktop status field "paused" applies only to history refresh.
        let paused = p["automationEnabled"] == false;
        ui.set_paused(paused);
        let status = if paused {
            "일시 정지"
        } else if !p["persistentError"].is_null() {
            "분석 환경 확인 필요"
        } else if p["workActive"] == true {
            "분석 중"
        } else if p["running"] == true {
            "대기 중"
        } else {
            "시작 전"
        };
        ui.set_status(
            if p.is_null() {
                String::new()
            } else {
                format!(
                    "{status}    {} {}\n분석 완료 {}장   ·   자동 분류 {}장",
                    text(&p["activeWork"], "seriesName"),
                    text(&p["activeWork"], "targetName"),
                    p["completed"],
                    p["confirmed"]
                )
            }
            .into(),
        );
    }
}

struct Controller {
    root: Option<PathBuf>,
    writer: Box<dyn Fn() -> Option<Arc<Editor>>>,
    held: Lease,
    session: Lease,
    cover_ids: RefCell<Vec<String>>,
    candidates: RefCell<Vec<String>>,
    requested: RefCell<HashSet<usize>>,
    state: RefCell<State>,
    version: Cell<usize>,
}
impl Drop for Controller {
    fn drop(&mut self) {
        #[cfg(feature = "home-account")]
        if let Some(e) = self.held.take() {
            e.inner.stop_organizer();
        }
    }
}
impl Controller {
    // Keep the same thumbnail model across reference changes. A different
    // scope gets a new model, so late decodes never populate another draft.
    fn candidates(&self, ui: &Organizer, state: &State) {
        let items = if state.mode == "preview" {
            state.photos()
        } else {
            &[]
        };
        let mut ids = self.candidates.borrow_mut();
        let refs = state.preview["refs"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        ui.set_reference_count(refs.len() as i32);
        ui.set_portrait(
            items
                .iter()
                .position(|item| Some(&item["assetId"]) == refs.first())
                .map_or(-1, |i| i as i32),
        );
        let changed = ids
            .iter()
            .map(String::as_str)
            .ne(items.iter().map(|v| text(v, "assetId")));
        if changed {
            *ids = items
                .iter()
                .map(|v| text(v, "assetId").to_owned())
                .collect();
            self.requested.borrow_mut().clear();
        }
        drop(ids);
        if changed {
            ui.set_candidates(ModelRc::new(VecModel::from(
                vec![crate::PromotionTile::default(); items.len()],
            )));
        }
        let model = ui.get_candidates();
        for (i, item) in items.iter().enumerate() {
            let mut tile = model.row_data(i).unwrap();
            let checked = refs.contains(&item["assetId"]);
            let cover = Some(&item["assetId"]) == refs.first();
            let excluded = state.excluded.contains(text(item, "assetId"));
            if changed || (tile.checked, tile.cover, tile.excluded) != (checked, cover, excluded) {
                tile.still = true;
                tile.checked = checked;
                tile.cover = cover;
                tile.excluded = excluded;
                model.set_row_data(i, tile);
            }
        }
    }

    fn load_candidates(&self, app: &Trial, first: i32, end: i32) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let ui = app.global::<Organizer>();
        if ui.get_mode() != "preview" || app.get_private_mode() || app.get_safe_only() {
            return;
        }
        let model = ui.get_candidates();
        let ids = self.candidates.borrow();
        let mut requested = self.requested.borrow_mut();
        let jobs = (first.max(0) as usize..ids.len().min(end.max(0) as usize))
            .filter(|i| requested.insert(*i))
            .map(|i| (i, ids[i].clone()))
            .collect::<Vec<_>>();
        if jobs.is_empty() {
            return;
        }
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let photos = jobs
                .into_iter()
                .map(|(i, id)| (i, load(&root, &id, false)))
                .collect::<Vec<_>>();
            let _ = tx.send(photos);
        });
        let weak = app.as_weak();
        slint::spawn_local(async move {
            let Ok(photos) = rx.await else { return };
            let Some(app) = weak.upgrade() else { return };
            if app.get_private_mode() || app.get_safe_only() {
                return;
            }
            for (i, photo) in photos {
                if let (Some(mut tile), Some(pixels)) = (model.row_data(i), photo) {
                    tile.photo = Image::from_rgb8(pixels);
                    model.set_row_data(i, tile);
                }
            }
        })
        .unwrap();
    }

    fn present_proposals(self: &Rc<Self>, app: &Trial, state: &State, version: usize) {
        let ui = app.global::<Organizer>();
        let items = state.filtered_proposals();
        let cards: Vec<ProposalCard> = items
            .iter()
            .map(|r| {
                let tag = text(r, "id");
                let (name, _) = crate::promotion::tag_name(tag);
                let sname = text(r, "seriesName");
                ProposalCard {
                    tag: tag.into(),
                    name: if name.is_empty() {
                        tag.into()
                    } else {
                        name.into()
                    },
                    series_id: text(r, "series").into(),
                    series_name: sname.into(),
                    count: r["count"].as_i64().unwrap_or(0) as i32,
                    inside_count: r["insideCount"].as_i64().unwrap_or(0) as i32,
                    detail: text(r, "detail").into(),
                    ..Default::default()
                }
            })
            .collect();
        let model = Rc::new(VecModel::from(cards));
        ui.set_proposals(model.clone().into());
        let Some(root) = self.root.clone() else {
            return;
        };
        let mut jobs = Vec::new();
        for (i, r) in items.iter().enumerate() {
            let samples: Vec<String> = r["samples"]
                .as_array()
                .into_iter()
                .flatten()
                .take(3)
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect();
            if !samples.is_empty() {
                jobs.push((i, samples));
            }
        }
        if jobs.is_empty() {
            return;
        }
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let mut results = Vec::new();
            for (i, ids) in jobs {
                let imgs: Vec<Option<Pixels>> =
                    ids.into_iter().map(|id| load(&root, &id, false)).collect();
                results.push((i, imgs));
            }
            let _ = tx.send(results);
        });
        let owner = Rc::downgrade(self);
        slint::spawn_local(async move {
            let Ok(results) = rx.await else { return };
            if !owner.upgrade().is_some_and(|c| c.version.get() == version) {
                return;
            }
            for (i, imgs) in results {
                if let Some(mut card) = model.row_data(i) {
                    if let Some(Some(p)) = imgs.first() {
                        card.thumb0 = Image::from_rgb8(p.clone());
                    }
                    if let Some(Some(p)) = imgs.get(1) {
                        card.thumb1 = Image::from_rgb8(p.clone());
                    }
                    if let Some(Some(p)) = imgs.get(2) {
                        card.thumb2 = Image::from_rgb8(p.clone());
                    }
                    model.set_row_data(i, card);
                }
            }
        })
        .unwrap();
    }

    fn clear(&self, app: &Trial) {
        self.version.set(self.version.get() + 1);
        let ui = app.global::<Organizer>();
        let old = self.state.take();
        self.session.take();
        self.cover_ids.borrow_mut().clear();
        self.candidates.borrow_mut().clear();
        self.requested.borrow_mut().clear();
        ui.set_candidates(Default::default());
        ui.set_proposals(Default::default());
        ui.set_suggest_series(Default::default());
        ui.set_undo_hidden_tag(Default::default());
        ui.set_enlarged(false);
        self.state.borrow().present(app, Images::default());
        ui.set_problem(Default::default());
        ui.set_name(Default::default());
        ui.set_review_open(false);
        ui.set_looks(false);
        app.global::<crate::Discovery>().invoke_close();
        ui.set_review_folders(Default::default());
        ui.set_sections(Default::default());
        ui.set_tiles(Default::default());
        ui.set_covers(Default::default());
        ui.set_total(0);
        ui.set_busy(false);
        if old.changed {
            if let Some(index) = old.overview.filter(|_| old.mode == "overview") {
                crate::home::review_count(
                    app,
                    index.total,
                    old.suggest_count,
                    !old.warning.is_empty(),
                );
            }
            ui.invoke_updated();
        }
    }

    fn run(self: &Rc<Self>, app: &Trial, op: String, index: i32) {
        let ui = app.global::<Organizer>();
        let Some(root) = self.root.clone() else {
            return;
        };
        if app.get_private_mode()
            || app.get_safe_only()
            || ui.get_busy()
            || ui.get_mode().is_empty()
            || !app.get_allow_asset_edit()
        {
            return;
        }
        if op == "discover" && ui.get_mode() == "suggest" {
            // Keep the open drafts when returning to this side.
            if !app.global::<crate::Discovery>().get_open() {
                let scope = self.state.borrow().scope.clone();
                ui.invoke_discover(scope.into());
            }
            return;
        }
        if op == "visit" {
            let id = self
                .state
                .borrow()
                .options
                .get(index as usize)
                .map(|r| text(r, "id").to_owned());
            if let Some(id) = id {
                self.clear(app);
                ui.invoke_visit(id.into());
            }
            return;
        }
        let mut state = self.state.take();
        if op == "overview" && state.mode == "confirm" && !state.history.is_empty() {
            if let Some(rows) = state.review_source.take() {
                self.return_to_overview(app, rows, &state.history, state.warning);
                return;
            }
        }
        // Keep a full-resolution photo in place when the selected person changes.
        // A pending upgrade still needs to finish under the new request version.
        let visible_photo = if state.mode == "confirm" && ui.get_main().size().width > 0 {
            state.queue.front().map(|row| text(row, "id").to_owned())
        } else {
            None
        };
        state.child_name = ui.get_child_name().to_string();
        let write = matches!(
            op.as_str(),
            "undo"
                | "create-child"
                | "accepted"
                | "accepted_wrong_region"
                | "rejected"
                | "register"
                | "approve"
                | "current-only"
                | "merge"
                | "ignore"
                | "restore"
                | "start"
                | "pause"
                | "resume"
        );
        ui.set_problem(Default::default());
        ui.set_busy(true);
        ui.set_saving(write);
        // Only the zoom view needs the original file. Grid edits use the
        // visible thumbnail model and do not wait for full-size decoding.
        let enlarged = ui.get_enlarged() || op == "inspect";
        let name = ui.get_name().to_string();
        let version = self.version.get() + 1;
        self.version.set(version);
        let editor = self.session.borrow().clone().or_else(|| (self.writer)());
        let (tx, rx) = futures_channel::oneshot::channel();
        let (upgrade, full) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            #[cfg(feature = "home-account")]
            let (result, lease) = {
                // Home can briefly own a separate editor while reading the
                // calendar. Retry acquisition on this worker, never the action.
                let mut acquired =
                    crate::asset_actions::editing::editor(Some(root.clone()), editor);
                for delay in [25, 50, 100, 200, 400] {
                    if acquired.is_ok() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                    acquired = crate::asset_actions::editing::editor(Some(root.clone()), None);
                }
                match acquired {
                    Ok(editor) => {
                        let result = state.step(&root, &editor, &op, index, name);
                        let lease = Some((
                            editor,
                            result.is_ok() && matches!(op.as_str(), "start" | "resume"),
                        ));
                        (result, lease)
                    }
                    Err(message) => (Err(message), None),
                }
            };
            #[cfg(not(feature = "home-account"))]
            let (result, lease) = {
                let _ = (editor, op, name, index);
                (Err::<(), _>("읽기 전용"), None::<(Arc<Editor>, bool)>)
            };
            // Hand the first usable photo to Slint before decoding the large
            // original or opening any reference files.
            let review = matches!(state.mode.as_str(), "confirm" | "revisit");
            if review {
                if let Some(row) = state.review_row() {
                    let refs = row["refs"].clone();
                    let id = text(row, "id").to_owned();
                    let mut images = Images::default();
                    let mut original = None;
                    if !state.transition || state.revisit.is_some() {
                        if let Some(asset) = crate::library::refresh(&root, &id).ok().flatten() {
                            let source = crate::layout::Images::catalog(vec![asset]);
                            if visible_photo.as_deref() == Some(id.as_str()) {
                                images.reuse_main = true;
                                original = Some(source);
                            } else if let Ok(thumb) = crate::loader::decode(None, &source, 0, false)
                            {
                                images.main = Some(thumb);
                                original = Some(source);
                            } else {
                                images.main = crate::loader::decode(None, &source, 0, true).ok();
                            }
                        }
                    }
                    if tx.send((state, result, images, lease)).is_err() {
                        return;
                    }
                    if upgrade.is_canceled() {
                        return;
                    }
                    let main = original
                        .and_then(|source| crate::loader::decode(None, &source, 0, true).ok());
                    let refs: Vec<_> = refs
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|r| load(&root, r.as_str()?, false))
                        .collect();
                    let _ = upgrade.send((main, refs));
                    return;
                }
            }
            let images = if enlarged {
                state.images(&root)
            } else {
                Images::default()
            };
            let _ = tx.send((state, result, images, lease));
        });
        let weak = app.as_weak();
        let owner = self.clone();
        slint::spawn_local(async move {
            let response = rx.await;
            let Some(app) = weak.upgrade() else { return };
            let ui = app.global::<Organizer>();
            if write {
                ui.set_saving(false);
            }
            if version != owner.version.get() || app.get_private_mode() || app.get_safe_only() {
                if let Ok((state, _, _, _)) = response {
                    if state.changed {
                        ui.invoke_updated();
                    }
                }
                return;
            }
            let Ok((state, result, images, lease)) = response else {
                ui.set_busy(false);
                ui.set_problem("목록 다시 열기 필요".into());
                return;
            };
            if let Some((editor, running)) = lease {
                if running {
                    owner.held.replace(Some(editor.clone()));
                }
                owner.session.replace(Some(editor));
            }
            ui.set_busy(false);
            owner.candidates(&ui, &state);
            state.present(&app, images);
            if state.mode == "preview" {
                owner.load_candidates(&app, 0, 18);
                if ui.get_portrait() >= 0 {
                    owner.load_candidates(&app, ui.get_portrait(), ui.get_portrait() + 1);
                }
            }
            if state.mode == "overview" {
                if let Some(index) = &state.overview {
                    index.present(&app, &owner, version);
                }
            }
            if state.mode == "suggest" {
                owner.present_proposals(&app, &state, version);
            }
            // Characters registered or hidden here change the other side too.
            let looks = app.global::<crate::Discovery>();
            if write && result.is_ok() {
                looks.invoke_close();
            }
            let discover = (state.mode == "suggest" && ui.get_looks() && !looks.get_open())
                .then(|| state.scope.clone());
            owner.state.replace(state);
            if let Err(message) = result {
                ui.set_problem(message.into());
            }
            if let Some(scope) = discover {
                ui.invoke_discover(scope.into());
            }
            drop(app);
            if let Ok((main, refs)) = full.await {
                let Some(app) = weak.upgrade() else { return };
                if version == owner.version.get() && !app.get_private_mode() && !app.get_safe_only()
                {
                    let ui = app.global::<Organizer>();
                    if let Some(main) = main {
                        ui.set_main(Image::from_rgb8(main));
                    }
                    ui.set_refs(ModelRc::new(VecModel::from(
                        refs.into_iter().map(Image::from_rgb8).collect::<Vec<_>>(),
                    )));
                }
            }
        })
        .unwrap();
    }
}
pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
    held: Lease,
) -> Lease {
    #[cfg(feature = "home-account")]
    attach_review_picker(app, root.clone());
    let control = Rc::new(Controller {
        root,
        writer: Box::new(writer),
        held,
        session: Default::default(),
        cover_ids: Default::default(),
        candidates: Default::default(),
        requested: Default::default(),
        state: Default::default(),
        version: Default::default(),
    });
    let session = control.session.clone();
    let ui = app.global::<Organizer>();
    let (weak, owner) = (app.as_weak(), control.clone());
    #[cfg(feature = "home-account")]
    {
        let weak = weak.clone();
        let owner = owner.clone();
        ui.on_refresh_pending(move || {
            if let Some(app) = weak.upgrade() {
                owner.refresh_overview(&app);
            }
        });
    }
    let (preview_app, preview) = (app.as_weak(), control.clone());
    ui.on_candidate_range(move |first, end| {
        preview.load_candidates(&preview_app.unwrap(), first, end)
    });
    // Used by the native check to open one form without enough images for a card.
    ui.on_proposal(move |scope, name, tag| {
        let app = weak.unwrap();
        let ui = app.global::<Organizer>();
        if app.get_private_mode()
            || app.get_safe_only()
            || !app.get_allow_asset_edit()
            || ui.get_saving()
            || !ui.get_mode().is_empty()
            || scope != app.get_series_id()
            || scope.is_empty()
        {
            return;
        }
        owner.state.replace(State {
            mode: "pick".into(),
            scope: scope.to_string(),
            tag: tag.to_string(),
            options: vec![json!({"id":scope.as_str(),"name":name.as_str()})],
            ..Default::default()
        });
        ui.set_name(
            crate::promotion::tag_name(&owner.state.borrow().tag)
                .0
                .into(),
        );
        ui.set_mode("preview".into());
        owner.run(&app, "preview".into(), 0);
    });
    let (weak, owner) = (app.as_weak(), control.clone());
    ui.on_open(move |mode, scope| {
        let app = weak.unwrap();
        let ui = app.global::<Organizer>();
        if app.get_private_mode()
            || app.get_safe_only()
            || !app.get_allow_asset_edit()
            || ui.get_saving()
            || !ui.get_mode().is_empty()
        {
            return;
        }
        owner.state.replace(State {
            mode: mode.to_string(),
            scope: scope.to_string(),
            ..Default::default()
        });
        ui.set_mode(mode.clone());
        owner.run(&app, mode.to_string(), -1);
    });
    let (weak, owner) = (app.as_weak(), control.clone());
    ui.on_run(move |op, index| owner.run(&weak.unwrap(), op.to_string(), index));
    ui.on_matching(|options, query| {
        ModelRc::new(VecModel::from(crate::find::name_hits(
            options.iter().map(|o| o.name),
            &query,
        )))
    });
    let weak = app.as_weak();
    ui.on_dismiss(move || control.clear(&weak.unwrap()));
    session
}
