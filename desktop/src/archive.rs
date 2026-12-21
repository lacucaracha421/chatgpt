//! PC Archive uses the desktop index in place. Only an explicit import enters Assets.
use crate::{
    home_notes::Editor, Archive, ArchiveCrumb, ArchiveNav, ArchiveSlot, ArchiveTag, ArchiveTile,
    Trial, VideoControls,
};
use app_lib::archive as api;
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::RefCell,
    io::Read,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

const PAGE: i64 = 120;
type Pixels = SharedPixelBuffer<Rgba8Pixel>;
type Writer = Rc<dyn Fn() -> Option<Arc<Editor>>>;

#[derive(Clone, Default, PartialEq, Eq, Hash)]
struct Place {
    scope: String,
    root: String,
    folder: String,
    tag: String,
}
impl Place {
    fn folder(root: &str, folder: &str) -> Self {
        Self {
            scope: "folder".into(),
            root: root.into(),
            folder: folder.into(),
            ..Default::default()
        }
    }
}
struct Link {
    place: Place,
    name: String,
    count: i64,
    depth: i32,
    offline: bool,
}
#[derive(Default)]
struct Row {
    id: String,
    root: String,
    folder: Option<String>,
    cover: String,
    name: String,
    meta: String,
    favorite: bool,
    tags: Vec<String>,
    video: bool,
    duration: i64,
    resume: i64,
    aspect: f32,
    size_text: String,
    dim_text: String,
    date_text: String,
    path_text: String,
}
#[derive(Default)]
struct Page {
    nav: Vec<Link>,
    rows: Vec<Row>,
    title: String,
    name: String,
    root_path: String,
    total: i64,
    pages: i32,
    empty: bool,
    offline: bool,
    message: String,
}
#[derive(Clone, Default)]
struct Location {
    place: Place,
    search: String,
    sort: usize,
    desc: bool,
    media: usize,
    recursive: bool,
    page: i32,
}
struct Job {
    op: String,
    value: String,
    ids: Vec<String>,
    folder: Option<String>,
    favorite: bool,
    editor: Option<Arc<Editor>>,
    reveal_folder: Option<Place>,
    tag_changes: (Vec<String>, Vec<String>),
}

fn size(bytes: i64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / 1073741824.)
    } else if bytes >= 1 << 20 {
        format!("{:.1} MB", bytes as f64 / 1048576.)
    } else {
        format!("{} KB", (bytes + 1023) / 1024)
    }
}
fn format_date(mtime_ms: i64) -> String {
    if mtime_ms <= 0 {
        return String::new();
    }
    let z = mtime_ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}
pub(crate) fn launch(path: &str, reveal: bool) -> Result<(), String> {
    let file = Path::new(path);
    let path = if reveal && !file.is_dir() {
        file.parent().ok_or("경로를 찾을 수 없음")?
    } else {
        file
    };
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut cmd = std::process::Command::new("explorer.exe");
        cmd.creation_flags(0x08000000);
        cmd
    };
    #[cfg(not(windows))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|_| "열기 실패".into())
}

fn apply(root: &Path, loc: &mut Location, job: Job) -> Result<Page, String> {
    let mut db = api::open_archive_db(root)?;
    let mut out = Page::default();
    let place = &mut loc.place;
    let value = job.value.trim();
    let ids = &job.ids;
    match job.op.as_str() {
        "connect" | "scan" => {
            if job.op == "connect" {
                let Some(path) = rfd::FileDialog::new()
                    .set_title("서고에 연결할 폴더 선택")
                    .pick_folder()
                else {
                    return load(&db, loc, out);
                };
                let added = api::add_root(&db, &path, None)?;
                *place = Place::folder(&added.id, "");
                loc.search.clear();
                loc.page = 0;
            }
            let r = api::scan_root(&mut db, &place.root)?;
            out.message = if r.accessible {
                format!(
                    "{}개 확인 · 추가 {} · 변경 {} · 연결 복구 {}",
                    r.scanned_files, r.added, r.updated, r.relinked
                )
            } else {
                "폴더 접근 실패 · 드라이브 연결 확인 필요".into()
            };
        }
        "rename" => {
            api::rename_root(&db, &place.root, value)?;
        }
        "disconnect" => {
            api::remove_root(&db, root, &place.root)?;
            *loc = Location::default();
        }
        "favorite" => {
            if let Some(id) = job.folder {
                api::set_folder_favorite(&db, &id, !job.favorite)?;
            } else {
                api::set_items_favorite(&db, ids, !job.favorite)?;
            }
        }
        "tags" | "untag" | "edit-tags" => {
            let (add, remove) = job.tag_changes;
            if let Some(id) = job.folder {
                api::set_folder_tags(&db, &id, &add, &remove)?;
            } else {
                api::set_items_tags(&db, ids, &add, &remove)?;
            }
        }
        "trash" => {
            let r = api::trash_entries(root, ids, &job.folder.into_iter().collect::<Vec<_>>())?;
            out.message = format!(
                "휴지통으로 {}개 이동 · 실패 {}개",
                r.trashed_items + r.trashed_folders,
                r.failures.len()
            );
        }
        "import" => {
            let files = ids
                .iter()
                .map(|id| api::resolve_item_open_path(root, id).map(PathBuf::from))
                .collect::<Result<Vec<_>, _>>()?;
            let editor = crate::asset_actions::editing::editor(Some(root.to_owned()), job.editor)?;
            let r = editor.inner.import_dropped(files, None, |_| {});
            out.message = format!(
                "에셋 추가 {} · 중복 {} · 확인 필요 {} · 실패 {}",
                r.added, r.duplicates, r.reviews, r.failed
            );
        }
        "external" | "reveal" => {
            let path = if let Some(id) = ids.first() {
                api::resolve_item_open_path(root, id)?
            } else {
                let target = job.reveal_folder.as_ref().unwrap_or(place);
                api::resolve_folder_open_path(root, &target.root, Some(&target.folder))?
            };
            launch(&path, job.op == "reveal")?;
            if job.op == "external" {
                if let Some(id) = ids.first() {
                    api::update_item_playback(&db, id, None, true)?;
                }
            }
        }
        _ => {}
    }
    load(&db, loc, out)
}

fn load(db: &rusqlite::Connection, loc: &mut Location, mut out: Page) -> Result<Page, String> {
    let roots = api::list_roots(db)?;
    out.empty = roots.is_empty();
    let place = &mut loc.place;
    if place.scope.is_empty()
        || (place.scope == "folder" && !roots.iter().any(|r| r.id == place.root))
    {
        *place = roots
            .first()
            .map(|r| Place::folder(&r.id, ""))
            .unwrap_or_default();
    }
    for (scope, title) in [("favorites", "즐겨찾기"), ("recent", "최근 본 항목")] {
        out.nav.push(Link {
            place: Place {
                scope: scope.into(),
                ..Default::default()
            },
            name: title.into(),
            count: -1,
            depth: 0,
            offline: false,
        });
        if place.scope == scope {
            out.title = title.into();
        }
    }
    for r in roots {
        out.nav.push(Link {
            place: Place::folder(&r.id, ""),
            name: r.name.clone(),
            count: r.item_count,
            depth: 0,
            offline: !r.accessible,
        });
        if place.root == r.id {
            out.name = r.name.clone();
            out.root_path = r.root_path.clone();
            out.title = if place.folder.is_empty() {
                r.name
            } else {
                format!("{}  ›  {}", r.name, place.folder.replace('/', "  ›  "))
            };
        }
        // SQL sorts by relative path. A similarly named sibling can occur
        // between a parent and its children, so walk parent links explicitly.
        let mut by_parent = std::collections::HashMap::<String, Vec<_>>::new();
        for f in api::list_root_folders(db, &r.id)? {
            by_parent
                .entry(f.parent_rel_path.clone().unwrap_or_default())
                .or_default()
                .push(f);
        }
        let mut pending = by_parent.remove("").unwrap_or_default();
        pending.reverse();
        while let Some(f) = pending.pop() {
            if let Some(children) = by_parent.remove(&f.rel_path) {
                pending.extend(children.into_iter().rev());
            }
            out.nav.push(Link {
                place: Place::folder(&r.id, &f.rel_path),
                name: f.name,
                count: f.recursive_item_count,
                depth: 1 + f.rel_path.matches('/').count() as i32,
                offline: !r.accessible,
            });
        }
    }
    for tag in api::list_tags(db)? {
        out.nav.push(Link {
            place: Place {
                scope: "tag".into(),
                tag: tag.name.clone(),
                ..Default::default()
            },
            name: tag.name,
            count: tag.item_count + tag.folder_count,
            depth: 0,
            offline: false,
        });
    }
    if place.scope == "tag" {
        out.title = format!("# {}", place.tag);
    }
    if out.empty {
        out.title = "서고".into();
        return Ok(out);
    }
    let recent = place.scope == "recent";
    let mut q = api::ArchiveQuery {
        root_id: (!place.root.is_empty()).then(|| place.root.clone()),
        folder_rel_path: Some(place.folder.clone()),
        recursive: loc.recursive,
        scope: Some(place.scope.clone()),
        tag: Some(place.tag.clone()),
        media_kind: Some(["all", "image", "video"][loc.media].into()),
        search: Some(loc.search.clone()),
        sort: Some(
            if recent {
                "recent"
            } else {
                ["name", "mtime", "size", "duration"][loc.sort]
            }
            .into(),
        ),
        direction: Some(if recent || loc.desc { "desc" } else { "asc" }.into()),
        limit: Some(PAGE),
        offset: Some(loc.page as i64 * PAGE),
    };
    let mut listing = api::query_listing(db, &q)?;
    out.total = listing.total_items;
    out.pages = ((out.total + PAGE - 1) / PAGE).max(1) as i32;
    if loc.page >= out.pages {
        loc.page = out.pages - 1;
        q.offset = Some(loc.page as i64 * PAGE);
        listing = api::query_listing(db, &q)?;
    }
    out.offline = !listing.root_accessible;
    if loc.page == 0 {
        for f in listing.folders {
            let count_text = format!("{}개", f.recursive_item_count);
            out.rows.push(Row {
                id: f.id,
                root: f.root_id,
                folder: Some(f.rel_path.clone()),
                cover: f.cover_item_id.unwrap_or_default(),
                name: f.name,
                meta: count_text.clone(),
                size_text: count_text,
                path_text: f.rel_path,
                favorite: f.favorite,
                tags: f.tags,
                ..Default::default()
            });
        }
    }
    for item in listing.items {
        let video = item.media_kind == "video";
        let size_text = size(item.byte_size);
        let dim_text = item
            .width
            .zip(item.height)
            .map(|(w, h)| format!("{w} × {h}"))
            .unwrap_or_default();
        let meta = if dim_text.is_empty() {
            size_text.clone()
        } else {
            format!("{dim_text}   {size_text}")
        };
        let path_text = if !out.root_path.is_empty() {
            format!(
                "{}\\{}",
                out.root_path.trim_end_matches(['\\', '/']),
                item.rel_path.replace('/', "\\")
            )
        } else {
            item.rel_path.clone()
        };
        out.rows.push(Row {
            cover: item.id.clone(),
            id: item.id,
            root: item.root_id,
            name: item.file_name,
            meta,
            size_text,
            dim_text,
            date_text: format_date(item.mtime_ms),
            path_text,
            favorite: item.favorite,
            tags: item.tags,
            video,
            duration: item.duration_ms.unwrap_or_default(),
            resume: item.resume_ms,
            aspect: item
                .width
                .zip(item.height)
                .filter(|&(w, h)| w > 0 && h > 0)
                .map(|(w, h)| (w as f32 / h as f32).clamp(0.58, 2.0))
                .unwrap_or_default(),
            ..Default::default()
        });
    }
    Ok(out)
}

#[derive(Default)]
struct Session {
    expanded: std::collections::HashMap<Place, bool>,
    loc: Location,
    page: Page,
    revision: Arc<AtomicUsize>,
    media: Arc<AtomicUsize>,
    history: Vec<(Location, f32, i32)>,
}
fn publish_nav(ui: &Archive, session: &Session) {
    let selected = &session.loc.place;
    let links = &session.page.nav;
    let filter = ui.get_nav_filter().to_lowercase();
    let filtering = !filter.is_empty();
    let tags_folded = ui.get_tags_folded();
    let has_tags = links.iter().any(|l| l.place.scope == "tag");
    let mut hidden = None;
    let mut nav = Vec::new();
    let mut tag_start = -1i32;
    for (index, item) in links.iter().enumerate() {
        let is_tag = item.place.scope == "tag";
        if is_tag && tags_folded && !filtering {
            continue;
        }
        if filtering {
            if index < 2 {
                continue;
            }
            if !item.name.to_lowercase().contains(&filter) {
                continue;
            }
        } else {
            if hidden.is_some_and(|depth| item.depth > depth) {
                continue;
            }
            hidden = None;
        }
        let branch = !filtering
            && links
                .get(index + 1)
                .is_some_and(|next| next.depth > item.depth);
        let place = &item.place;
        let expanded = branch && session.expanded.get(place).copied().unwrap_or(false);
        if branch && !expanded {
            hidden = Some(item.depth);
        }
        if is_tag && tag_start < 0 {
            tag_start = nav.len() as i32;
        }
        nav.push(ArchiveNav {
            index: index as i32,
            branch,
            expanded,
            name: item.name.as_str().into(),
            count: item.count as i32,
            depth: if filtering && !is_tag { 0 } else { item.depth },
            offline: item.offline,
            kind: place.scope.as_str().into(),
            active: place == selected,
        });
    }
    ui.set_has_tags(has_tags && !filtering);
    ui.set_tag_start(if has_tags && !filtering {
        if tag_start >= 0 {
            tag_start
        } else {
            nav.len() as i32
        }
    } else {
        -1
    });
    ui.set_nav(ModelRc::new(VecModel::from(nav)));
}

fn publish(ui: &Archive, s: &Session, covers: &std::collections::HashMap<String, Image>) {
    let p = &s.page;
    let loc = &s.loc;
    publish_nav(ui, s);
    let folder_count = p.rows.iter().take_while(|r| r.folder.is_some()).count() as i32;
    let mut crumbs = Vec::new();
    if loc.place.scope == "folder" && !loc.place.root.is_empty() {
        crumbs.push(ArchiveCrumb {
            name: p.name.as_str().into(),
            path: "".into(),
        });
        if !loc.place.folder.is_empty() {
            let mut acc = String::new();
            for seg in loc.place.folder.split('/').filter(|s| !s.is_empty()) {
                if !acc.is_empty() {
                    acc.push('/');
                }
                acc.push_str(seg);
                crumbs.push(ArchiveCrumb {
                    name: seg.into(),
                    path: acc.as_str().into(),
                });
            }
        }
    }
    ui.set_crumbs(ModelRc::new(VecModel::from(crumbs)));
    ui.set_folder_count(folder_count);
    ui.set_tiles(ModelRc::new(VecModel::from(
        p.rows
            .iter()
            .map(|r| ArchiveTile {
                name: r.name.as_str().into(),
                meta: r.meta.as_str().into(),
                tags: r.tags.join(", ").into(),
                size_text: r.size_text.as_str().into(),
                dim_text: r.dim_text.as_str().into(),
                date_text: r.date_text.as_str().into(),
                path_text: r.path_text.as_str().into(),
                folder: r.folder.is_some(),
                video: r.video,
                favorite: r.favorite,
                duration: r.duration as i32,
                resume: r.resume as i32,
                cover: covers.get(&r.cover).cloned().unwrap_or_default(),
                ..Default::default()
            })
            .collect::<Vec<_>>(),
    )));
    if ui.get_inspected() >= p.rows.len() as i32 {
        ui.set_inspected(-1);
        ui.set_drawer_open(false);
    }
    ui.set_heading(p.title.as_str().into());
    ui.set_root_name(p.name.as_str().into());
    ui.set_folder(!loc.place.root.is_empty());
    ui.set_deep(!loc.place.folder.is_empty());
    ui.set_recent(loc.place.scope == "recent");
    ui.set_history(!s.history.is_empty());
    ui.set_total(p.total as i32);
    ui.set_empty(p.empty);
    ui.set_offline(p.offline);
    ui.set_pages(p.pages);
    ui.set_page(loc.page);
    ui.set_search(loc.search.as_str().into());
    ui.set_media(loc.media as i32);
    ui.set_sort(loc.sort as i32);
    ui.set_desc(loc.desc);
    ui.set_recursive(loc.recursive);
    ui.set_message(p.message.as_str().into());
    ui.set_marked(0);
    ui.set_revision(ui.get_revision().wrapping_add(1));
}

// Separate folders into a compact collapsible band above files, and lay out
// files as a masonry wall, equal grid, or Explorer-style table list.
fn arrange(app: &Trial, session: Rc<RefCell<Session>>) {
    let ui = app.global::<Archive>();
    let weak = app.as_weak();
    ui.on_arrange(move |total_width| {
        let app = weak.unwrap();
        let ui = app.global::<Archive>();
        let session = session.borrow();
        let columns = ui.get_columns().clamp(2, 8) as usize;
        let cell = (total_width / columns as f32).max(1.);
        let list_view = ui.get_list_view();
        let folder_count = session
            .page
            .rows
            .iter()
            .take_while(|r| r.folder.is_some())
            .count();
        let folders_collapsed = ui.get_folders_collapsed();
        let show_all_folders = ui.get_show_all_folders();
        let folder_cap = if show_all_folders {
            folder_count
        } else {
            folder_count.min(8)
        };
        let mut slots = Vec::with_capacity(session.page.rows.len());
        let mut y_cursor = 0f32;
        if folder_count > 0 {
            y_cursor = 34.;
            let fcols = (total_width / 158.).round().max(1.) as usize;
            let fwidth = total_width / fcols as f32;
            for idx in 0..folder_count {
                if folders_collapsed || idx >= folder_cap {
                    slots.push(ArchiveSlot {
                        column: 0,
                        x: 0.,
                        width: 0.,
                        top: y_cursor,
                        height: 0.,
                    });
                } else {
                    let col = idx % fcols;
                    let row = idx / fcols;
                    slots.push(ArchiveSlot {
                        column: col as i32,
                        x: col as f32 * fwidth,
                        width: (fwidth - 7.).max(1.),
                        top: y_cursor + row as f32 * fwidth,
                        height: (fwidth - 7.).max(1.),
                    });
                }
            }
            if !folders_collapsed && folder_cap > 0 {
                let frows = (folder_cap + fcols - 1) / fcols;
                y_cursor += frows as f32 * fwidth + 8.;
            } else {
                y_cursor += 6.;
            }
            ui.set_files_y(y_cursor);
            y_cursor += 30.;
        } else {
            ui.set_files_y(-1.);
        }
        if list_view {
            y_cursor += 34.;
            for _ in &session.page.rows[folder_count..] {
                slots.push(ArchiveSlot {
                    column: 0,
                    x: 0.,
                    width: total_width.max(1.),
                    top: y_cursor,
                    height: 44.,
                });
                y_cursor += 44.;
            }
            ui.set_extent(y_cursor + 20.);
        } else {
            let mut bottoms = vec![y_cursor; columns];
            for item in &session.page.rows[folder_count..] {
                let col = (0..columns)
                    .min_by(|&a, &b| bottoms[a].total_cmp(&bottoms[b]))
                    .unwrap();
                let art = if ui.get_masonry() {
                    let ratio = if item.aspect > 0. {
                        item.aspect
                    } else if item.video {
                        1.6
                    } else {
                        0.8
                    };
                    (cell - 10.).max(1.) / ratio
                } else {
                    cell * 0.86
                };
                let height = art.round() + if ui.get_captions() { 55. } else { 10. };
                slots.push(ArchiveSlot {
                    column: col as i32,
                    x: col as f32 * cell,
                    width: cell,
                    top: bottoms[col],
                    height,
                });
                bottoms[col] += height + 6.;
            }
            ui.set_extent(bottoms.into_iter().fold(y_cursor, f32::max) + 20.);
        }
        ui.set_slots(ModelRc::new(VecModel::from(slots)));
    });
    let weak = app.as_weak();
    ui.on_move_cursor(move |across, down| {
        let app = weak.unwrap();
        let ui = app.global::<Archive>();
        let slots = ui.get_slots();
        let current = ui.get_cursor();
        let Some(slot) = slots.row_data(current as usize).filter(|s| s.height > 0.) else {
            return slots
                .iter()
                .position(|s| s.height > 0.)
                .map_or(-1, |i| i as i32);
        };
        if ui.get_list_view() && down != 0 {
            let mut next = current + down;
            while let Some(row) = slots.row_data(next as usize) {
                if row.height > 0. {
                    return next;
                }
                next += down;
            }
            return current;
        }
        let center = |s: &ArchiveSlot| s.top + s.height / 2.;
        let here = center(&slot);
        slots
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.height > 0.
                    && s.column == slot.column + across
                    && (down == 0 || (center(s) - here) * down as f32 > 0.)
            })
            .min_by(|(_, a), (_, b)| {
                (center(a) - here)
                    .abs()
                    .total_cmp(&(center(b) - here).abs())
            })
            .map(|(i, _)| i as i32)
            .unwrap_or(current)
    });
}

fn tags(app: &Trial, session: Rc<RefCell<Session>>) {
    let weak = app.as_weak();
    app.global::<Archive>().on_edit_tags(move |mode, index| {
        let app = weak.unwrap();
        let ui = app.global::<Archive>();
        if ui.get_busy() || !ui.get_opened() || app.get_private_mode() {
            return;
        }
        let s = session.borrow();
        let mut names = std::collections::BTreeSet::new();
        for link in s.page.nav.iter().filter(|n| n.place.scope == "tag") {
            names.insert(link.name.clone());
        }
        let current = if index >= 0 {
            let Some(item) = s.page.rows.get(index as usize) else {
                return;
            };
            names.extend(item.tags.iter().cloned());
            item.tags.as_slice()
        } else {
            if ui.get_marked() == 0 || !matches!(mode.as_str(), "tags" | "untag") {
                return;
            }
            &[]
        };
        let choices = names
            .into_iter()
            .map(|name| {
                let initial = current.contains(&name);
                ArchiveTag {
                    name: name.into(),
                    initial,
                    chosen: initial,
                }
            })
            .collect::<Vec<_>>();
        ui.set_tags(ModelRc::new(VecModel::from(choices)));
        ui.set_tag_target(index);
        ui.set_tag_changed(false);
        ui.set_tag_mode(if index >= 0 { "edit-tags".into() } else { mode });
    });
    let weak = app.as_weak();
    app.global::<Archive>().on_choose_tag(move |index| {
        let app = weak.unwrap();
        let ui = app.global::<Archive>();
        let tags = ui.get_tags();
        if let Some(mut tag) = tags.row_data(index as usize) {
            tag.chosen = !tag.chosen;
            tags.set_row_data(index as usize, tag);
            ui.set_tag_changed(tags.iter().any(|tag| tag.chosen != tag.initial));
        }
    });
}

fn tag_changes(ui: &Archive<'_>, op: &str, index: i32, value: &str) -> (Vec<String>, Vec<String>) {
    use std::collections::BTreeSet;
    let mut add = BTreeSet::new();
    let mut remove = BTreeSet::new();
    if matches!(op, "tags" | "untag" | "edit-tags") {
        let typed = value
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        if op == "untag" {
            remove.extend(typed);
        } else {
            add.extend(typed);
        }
        if ui.get_tag_mode() == op && ui.get_tag_target() == index {
            for tag in ui.get_tags().iter().filter(|t| t.chosen != t.initial) {
                if op == "untag" || !tag.chosen {
                    if !add.contains(tag.name.as_str()) {
                        remove.insert(tag.name.to_string());
                    }
                } else {
                    add.insert(tag.name.to_string());
                }
            }
        }
    }
    (add.into_iter().collect(), remove.into_iter().collect())
}

pub(crate) fn attach(app: &Trial, root: PathBuf, writer: Writer) {
    let session = Rc::new(RefCell::new(Session::default()));
    let ui = app.global::<Archive>();
    ui.set_available(true);
    arrange(app, session.clone());
    tags(app, session.clone());
    let filter_session = session.clone();
    let filter_weak = app.as_weak();
    ui.on_filter_nav(move |q| {
        let app = filter_weak.unwrap();
        let ui = app.global::<Archive>();
        ui.set_nav_filter(q);
        publish_nav(&ui, &filter_session.borrow());
    });
    let tags_session = session.clone();
    let tags_weak = app.as_weak();
    ui.on_toggle_tags(move || {
        let app = tags_weak.unwrap();
        let ui = app.global::<Archive>();
        ui.set_tags_folded(!ui.get_tags_folded());
        publish_nav(&ui, &tags_session.borrow());
    });
    let covers_queue = media(app, root.clone(), session.clone());
    let weak = app.as_weak();
    ui.on_request(move |op, index, value| {
        let app = weak.unwrap();
        let ui = app.global::<Archive>();
        let mut s = session.borrow_mut();
        if op == "close" {
            covers_queue.clear();
            s.revision.fetch_add(1, Ordering::Relaxed);
            s.media.fetch_add(1, Ordering::Relaxed);
            s.page = Page::default();
            s.expanded.clear();
            ui.set_folders_collapsed(true);
            ui.set_show_all_folders(false);
            ui.set_tag_mode(Default::default());
            ui.set_tags(Default::default());
            ui.set_tiles(Default::default());
            ui.set_nav(Default::default());
            ui.set_message(Default::default());
            ui.set_heading(Default::default());
            ui.set_root_name(Default::default());
            ui.set_search(Default::default());
            ui.set_nav_filter(Default::default());
            ui.set_crumbs(Default::default());
            ui.set_folder_count(0);
            ui.set_files_y(-1.);
            ui.set_drawer_open(false);
            ui.set_inspected(-1);
            // A mutating request owns the session until its worker returns, even across F8.
            ui.set_busy(ui.get_saving());
            ui.set_marked(0);
            return;
        }
        if !ui.get_opened() || app.get_private_mode() || ui.get_busy() {
            return;
        }
        if ui.get_current() >= 0
            && (index != ui.get_current()
                || !matches!(
                    op.as_str(),
                    "edit-tags" | "favorite" | "import" | "reveal" | "external"
                ))
        {
            return;
        }
        let mut loc = s.loc.clone();
        let mut ids = vec![];
        let mut folder = None;
        let mut favorite = false;
        let mut push = false;
        let mut restore = None;
        let mut reveal_folder = None;
        let mut reset = true;
        match op.as_str() {
            "load" | "connect" | "disconnect" => {}
            "scan" | "rename" if !loc.place.root.is_empty() => {
                reset = false;
            }
            "back" => {
                let Some(prev) = s.history.last() else { return };
                loc = prev.0.clone();
                restore = Some((prev.1, prev.2));
            }
            "up" => {
                loc.place.folder = loc
                    .place
                    .folder
                    .rsplit_once('/')
                    .map_or("", |(p, _)| p)
                    .to_owned();
                push = true;
            }
            "crumb" => {
                loc.place.folder = value.to_string();
                push = true;
            }
            "nav" | "toggle" => {
                let Some(entry) = ui.get_nav().row_data(index as usize) else {
                    return;
                };
                let Some(n) = s.page.nav.get(entry.index as usize) else {
                    return;
                };
                if op == "toggle" {
                    if entry.branch {
                        let key = n.place.clone();
                        s.expanded.insert(key, !entry.expanded);
                        publish_nav(&ui, &s);
                    }
                    return;
                }
                loc.place = n.place.clone();
                push = true;
            }
            "folder" => {
                let Some(r) = s.page.rows.get(index as usize) else {
                    return;
                };
                let Some(path) = &r.folder else { return };
                loc.place = Place::folder(&r.root, path);
                push = true;
            }
            "page" => {
                loc.page = index.clamp(0, (s.page.pages - 1).max(0));
            }
            "search" => {
                loc.search = value.trim().into();
                loc.page = 0;
            }
            "media" => {
                loc.media = index.clamp(0, 2) as usize;
                loc.page = 0;
            }
            "sort" => {
                loc.sort = index.clamp(0, 3) as usize;
                loc.desc = loc.sort != 0;
                loc.page = 0;
            }
            "reverse" => {
                loc.desc = !loc.desc;
                loc.page = 0;
            }
            "recursive" => {
                loc.recursive = !loc.recursive;
                loc.page = 0;
            }
            "select" | "all" | "clear" => {
                let tiles = ui.get_tiles();
                let mut count = 0;
                for (i, mut row) in tiles.iter().enumerate() {
                    if row.folder {
                        continue;
                    }
                    if op != "select" || i == index as usize {
                        row.marked = match op.as_str() {
                            "all" => true,
                            "clear" => false,
                            _ => !row.marked,
                        };
                        tiles.set_row_data(i, row.clone());
                    }
                    count += i32::from(row.marked);
                }
                ui.set_marked(count);
                return;
            }
            "reveal" if index < 0 && !loc.place.root.is_empty() => {
                reset = false;
            }
            "tags" | "untag" | "edit-tags" | "favorite" | "trash" | "import" | "external"
            | "reveal" => {
                reset = false;
                if index >= 0 {
                    let Some(r) = s.page.rows.get(index as usize) else {
                        return;
                    };
                    if let Some(path) = &r.folder {
                        if op == "reveal" {
                            reveal_folder = Some(Place::folder(&r.root, path));
                        } else {
                            folder = Some(r.id.clone());
                        }
                    } else {
                        ids.push(r.id.clone());
                    }
                    favorite = r.favorite;
                } else {
                    favorite = true;
                    for (i, t) in ui.get_tiles().iter().enumerate().filter(|(_, t)| t.marked) {
                        ids.push(s.page.rows[i].id.clone());
                        favorite &= t.favorite;
                    }
                    if ids.is_empty() {
                        return;
                    }
                }
            }
            _ => return,
        }
        if push {
            loc.search.clear();
            loc.page = 0;
            push = loc.place != s.loc.place;
        }
        let editor = (op == "import").then(|| writer()).flatten();
        let job = Job {
            op: op.to_string(),
            value: value.to_string(),
            ids,
            folder,
            favorite,
            editor,
            reveal_folder,
            tag_changes: tag_changes(&ui, op.as_str(), index, value.as_str()),
        };
        let root = root.clone();
        covers_queue.clear();
        let ticket = s.revision.fetch_add(1, Ordering::Relaxed) + 1;
        let state = session.clone();
        let weak = app.as_weak();
        let saving = matches!(
            op.as_str(),
            "connect"
                | "scan"
                | "rename"
                | "disconnect"
                | "tags"
                | "untag"
                | "edit-tags"
                | "favorite"
                | "trash"
                | "import"
        );
        ui.set_saving(saving);
        ui.set_busy(true);
        ui.set_message(Default::default());
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let result = apply(&root, &mut loc, job);
            let _ = tx.send((loc, result));
        });
        slint::spawn_local(async move {
            let result = rx.await;
            let Some(app) = weak.upgrade() else { return };
            if op == "import" {
                if app.get_private_mode() {
                    app.set_pending_refresh(true);
                } else {
                    app.global::<crate::Organizer>().invoke_updated();
                }
            }
            let ui = app.global::<Archive>();
            let mut s = state.borrow_mut();
            if !saving && ticket != s.revision.load(Ordering::Relaxed) {
                return;
            }
            ui.set_saving(false);
            ui.set_busy(false);
            if !ui.get_opened() || app.get_private_mode() {
                return;
            }
            let Ok((loc, Ok(page))) = result else {
                ui.set_message(
                    match op.as_str() {
                        "connect" | "scan" => "폴더 확인 실패 · 연결 및 읽기 권한 확인 필요",
                        "external" | "reveal" => "파일 또는 폴더 열기 실패 · 연결 확인 필요",
                        "import" => "에셋 가져오기 실패 · 파일과 보관함 연결 확인 필요",
                        _ => "서고 새로고침 실패 · 연결 확인 후 다시 시도",
                    }
                    .into(),
                );
                return;
            };
            if push {
                let prev = s.loc.clone();
                s.history.push((prev, ui.get_scroll(), ui.get_cursor()));
            }
            if let Some((scroll, cursor)) = restore {
                s.history.pop();
                ui.set_scroll(scroll);
                ui.set_cursor(cursor);
            }
            if op == "disconnect" {
                s.history.clear();
            }
            let mut covers = std::collections::HashMap::new();
            if !matches!(op.as_str(), "connect" | "scan" | "disconnect" | "load") {
                for (r, t) in s.page.rows.iter().zip(ui.get_tiles().iter()) {
                    if t.cover.size().width > 0 {
                        covers.insert(r.cover.clone(), t.cover);
                    }
                }
            }
            // A favorite or tag edit can move an item or remove it from
            // the current scope. Never display another file at its old index.
            let viewing = ui.get_current();
            let viewer = s.page.rows.get(viewing as usize).and_then(|r| {
                page.rows
                    .iter()
                    .position(|next| next.id == r.id && next.folder.is_none())
            });
            if viewing >= 0 && viewer.is_none() {
                drop(s);
                ui.invoke_view(-1);
                let player = app.global::<VideoControls>();
                if player.get_expanded() {
                    player.invoke_expand(false);
                }
                s = state.borrow_mut();
            }
            if s.loc.place != loc.place {
                ui.set_folders_collapsed(true);
                ui.set_show_all_folders(false);
            }
            s.loc = loc;
            s.page = page;
            if reset && restore.is_none() {
                ui.set_scroll(0.);
                ui.set_cursor(-1);
            }
            publish(&ui, &s, &covers);
            if let Some(index) = viewer {
                ui.set_current(index as i32);
                ui.set_cursor(index as i32);
                if !s.page.rows[index].video
                    && ui.get_original().size().width == 0
                    && !ui.get_error()
                {
                    drop(s);
                    ui.invoke_view(index as i32);
                }
            }
        })
        .unwrap();
    });
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct FrameKey {
    revision: i32,
    index: usize,
    id: String,
}

type Images = lite_image::ImageLoader<FrameKey, Pixels>;
type History = std::sync::mpsc::Sender<(String, Option<i64>, bool)>;

// The grid and the viewer have separate queues so a folder full of videos
// cannot delay a full-size picture. Never put pixels into the event queue.
fn image_loader(
    app: &Trial,
    budget_mb: usize,
    workers: usize,
    decode: impl Fn(&str) -> Result<Pixels, String> + Send + Sync + 'static,
    present: impl Fn(&Archive, &FrameKey, &Images) + Send + Sync + 'static,
) -> Arc<Images> {
    let weak = app.as_weak();
    let present = Arc::new(present);
    Arc::new_cyclic(|loader: &std::sync::Weak<Images>| {
        let loader = loader.clone();
        Images::with_decoder(
            budget_mb,
            workers,
            move |key: &FrameKey| {
                let pixels = decode(&key.id)?;
                let size = pixels.as_bytes().len();
                Ok((pixels, size))
            },
            move |key| {
                let loader = loader.clone();
                let key = key.clone();
                let present = present.clone();
                let _ = weak.upgrade_in_event_loop(move |app| {
                    let ui = app.global::<Archive>();
                    if !ui.get_opened()
                        || app.get_private_mode()
                        || ui.get_revision() != key.revision
                    {
                        return;
                    }
                    if let Some(loader) = loader.upgrade() {
                        present(&ui, &key, &loader);
                    }
                });
            },
        )
    })
}

fn present_picture(ui: &Archive, key: &FrameKey, images: &Images, history: &History) {
    if ui.get_current() != key.index as i32 || ui.get_original().size().width > 0 {
        return;
    }
    match images.lookup(key) {
        lite_image::ImageLookup::Ready(pixels) => {
            ui.set_original(Image::from_rgba8((*pixels).clone()));
            let _ = history.send((key.id.clone(), None, true));
        }
        lite_image::ImageLookup::Error(_) => {
            ui.set_error(true);
            images.evict(key);
        }
        lite_image::ImageLookup::Loading => {}
    }
}

fn media(app: &Trial, root: PathBuf, state: Rc<RefCell<Session>>) -> Arc<Images> {
    let path = root.clone();
    let dimensions = state.clone();
    let window = app.as_weak();
    app.global::<Archive>().on_measure(move |index, aspect| {
        if let Some(source) = dimensions
            .borrow_mut()
            .page
            .rows
            .get_mut(index as usize)
            .filter(|r| r.aspect == 0.)
        {
            source.aspect = aspect.clamp(0.58, 2.0);
            let app = window.unwrap();
            let ui = app.global::<Archive>();
            ui.set_measured(ui.get_measured().wrapping_add(1));
        }
    });
    let covers = image_loader(
        app,
        16,
        6,
        move |id| {
            let bytes = api::load_or_generate_thumbnail(&path, id)?;
            crate::works::decode_image(&bytes, 320, false).ok_or_else(|| "thumbnail".into())
        },
        move |ui, key, covers| {
            let model = ui.get_tiles();
            if let (Some(mut row), lite_image::ImageLookup::Ready(pixels)) =
                (model.row_data(key.index), covers.lookup(key))
            {
                // New scans have no dimensions until the first thumbnail is generated.
                // Reuse its measured aspect without another disk pass or catalog reload.
                if !row.folder {
                    ui.invoke_measure(
                        key.index as i32,
                        pixels.width() as f32 / pixels.height().max(1) as f32,
                    );
                }
                row.cover = Image::from_rgba8((*pixels).clone());
                model.set_row_data(key.index, row);
            }
            // The model now owns the buffer. A failed cover may retry on a later visit.
            covers.evict(key);
        },
    );
    let snapshot = state.clone();
    let weak = app.as_weak();
    let queue = covers.clone();
    app.global::<Archive>().on_range(move |offset, height| {
        let app = weak.unwrap();
        let ui = app.global::<Archive>();
        if !ui.get_opened() || app.get_private_mode() {
            return;
        }
        let s = snapshot.borrow();
        let tiles = ui.get_tiles();
        let slots = ui.get_slots();
        let bottom = offset + height + 64.;
        let mut first = slots.row_count();
        let mut end = 0;
        let mut needed = Vec::new();
        for (i, slot) in slots.iter().take(s.page.rows.len()).enumerate() {
            if slot.height <= 0. {
                continue;
            }
            if slot.top >= bottom {
                break;
            }
            if slot.top + slot.height < offset - 64. {
                continue;
            }
            first = first.min(i);
            end = i + 1;
            let id = &s.page.rows[i].cover;
            if !id.is_empty() && tiles.row_data(i).is_some_and(|t| t.cover.size().width == 0) {
                needed.push(FrameKey {
                    revision: ui.get_revision(),
                    index: i,
                    id: id.clone(),
                });
            }
        }
        ui.set_begin(first.min(end) as i32);
        ui.set_end(end as i32);
        queue.request(None, &needed);
    });
    let log = root.clone();
    let (tx, rx) = std::sync::mpsc::channel::<(String, Option<i64>, bool)>();
    std::thread::spawn(move || {
        for (id, ms, opened) in rx {
            if let Ok(db) = api::open_archive_db(&log) {
                let _ = api::update_item_playback(&db, &id, ms, opened);
            }
        }
    });
    let weak = app.as_weak();
    let path = root.clone();
    let history = tx.clone();
    let pictures = image_loader(
        app,
        128,
        2,
        move |id| read_picture(&path, id),
        move |ui, key, images| present_picture(ui, key, images, &history),
    );
    let view = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .unwrap();
    let restart = state.clone();
    let history = tx.clone();
    let owner = app.as_weak();
    app.global::<Archive>().on_restart(move || {
        let app = owner.unwrap();
        let ui = app.global::<Archive>();
        if !app.get_archive_video() || app.get_private_mode() || ui.get_resumed() <= 0 {
            return;
        }
        let index = ui.get_current() as usize;
        let mut s = restart.borrow_mut();
        let Some(row) = s.page.rows.get_mut(index) else {
            return;
        };
        row.resume = 0;
        let _ = history.send((row.id.clone(), Some(0), false));
        let tiles = ui.get_tiles();
        if let Some(mut tile) = tiles.row_data(index) {
            tile.resume = 0;
            tiles.set_row_data(index, tile);
        }
        ui.set_resumed(0);
        let clock = app.global::<VideoControls>();
        clock.set_position_ms(0);
        clock.invoke_seek(0);
    });
    app.global::<Archive>().on_view(move |index| {
        let app = weak.unwrap();
        let ui = app.global::<Archive>();
        let mut s = state.borrow_mut();
        let prev = ui.get_current();
        if prev >= 0 && app.get_archive_video() {
            let clock = app.global::<VideoControls>();
            let ms = clock.get_position_ms();
            let length = clock.get_duration_ms();
            if ms > 0 && length > 0 && ui.get_resume_at() == 0 {
                let pos = if ms + 1500 >= length { 0 } else { ms };
                if let Some(row) = s.page.rows.get_mut(prev as usize) {
                    row.resume = pos as i64;
                    let _ = tx.send((row.id.clone(), Some(pos as i64), false));
                    let tiles = ui.get_tiles();
                    if let Some(mut tile) = tiles.row_data(prev as usize) {
                        tile.resume = pos;
                        tiles.set_row_data(prev as usize, tile);
                    }
                }
            }
            if index == -2 {
                return;
            }
            app.invoke_play_drop_video(Default::default());
        }
        if index == -2 {
            return;
        }
        let epoch = s.media.clone();
        let ticket = epoch.fetch_add(1, Ordering::Relaxed) + 1;
        ui.set_current(-1);
        ui.set_original(Default::default());
        ui.set_error(false);
        ui.set_resumed(0);
        ui.set_viewer_menu(Default::default());
        ui.set_resume_at(0);
        if index < 0 || app.get_private_mode() || !ui.get_opened() {
            pictures.clear();
            return;
        }
        let Some(row) = s
            .page
            .rows
            .get(index as usize)
            .filter(|r| r.folder.is_none())
        else {
            return;
        };
        ui.set_message(Default::default());
        let id = row.id.clone();
        let resume = row.resume;
        ui.set_current(index);
        ui.set_cursor(index);
        if !row.video {
            let revision = ui.get_revision();
            let key = FrameKey {
                revision,
                index: index as usize,
                id,
            };
            let direction = if prev > index { -1 } else { 1 };
            let nearby: Vec<_> = [direction, -direction, 2 * direction]
                .into_iter()
                .filter_map(|offset| {
                    let index = (index + offset) as usize;
                    let row = s.page.rows.get(index)?;
                    (!row.video && row.folder.is_none()).then(|| FrameKey {
                        revision,
                        index,
                        id: row.id.clone(),
                    })
                })
                .collect();
            pictures.request(Some(key.clone()), &nearby);
            present_picture(&ui, &key, &pictures, &tx);
            return;
        }
        pictures.request(None, &[]);
        let root = root.clone();
        let weak = app.as_weak();
        let tx = tx.clone();
        view.spawn(move || {
            if ticket != epoch.load(Ordering::Relaxed) {
                return;
            }
            let path = api::resolve_item_open_path(&root, &id)
                .ok()
                .and_then(|path| PathBuf::from(path).canonicalize().ok())
                .and_then(|path| crate::drop_preview::video_path(&path));
            let _ = weak.upgrade_in_event_loop(move |app| {
                let ui = app.global::<Archive>();
                if ticket != epoch.load(Ordering::Relaxed)
                    || app.get_private_mode()
                    || ui.get_current() != index
                {
                    return;
                }
                let Some(path) = path.filter(|_| app.get_can_play_drop()) else {
                    ui.set_error(true);
                    return;
                };
                ui.set_resume_at(resume as i32);
                app.invoke_play_drop_video(path.into());
                let _ = tx.send((id, None, true));
            });
        });
    });
    covers
}

fn read_picture(root: &Path, id: &str) -> Result<Pixels, String> {
    const LIMIT: u64 = 128 * 1024 * 1024;
    let (media, kind) = api::resolve_item_media(root, id)?;
    if kind != "image" || media.length > LIMIT {
        return Err("unsupported archive image".into());
    }
    let mut bytes = Vec::with_capacity(media.length as usize);
    media
        .file
        .take(LIMIT)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(LIMIT);
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    let (pixels, _) = lite_image::decode_rgba(&bytes, limits, 4096, |w, h| {
        crate::loader::Original(Pixels::new(w, h))
    })?;
    Ok(pixels.0)
}
