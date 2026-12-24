//! Keep window size beside the executable and the interactive library's
//! view settings in the user's config directory across pilot builds.
use super::Trial;
use serde_json::{json, Value};
use slint::{CloseRequestResponse, ComponentHandle, LogicalSize, Model};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub(crate) fn library_key(app: &Trial) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    app.get_library_location().as_str().hash(&mut h);
    format!("{:016x}", h.finish())
}

fn supported_zoom(percent: i32) -> bool {
    matches!(percent, 80 | 90 | 100 | 110 | 125 | 150)
}

fn system_scale(app: &Trial) -> f32 {
    use slint::winit_030::WinitWindowAccessor;
    let window = app.window();
    std::env::var("SLINT_SCALE_FACTOR")
        .ok()
        .and_then(|value| value.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.)
        .or_else(|| window.with_winit_window(|w| w.scale_factor() as f32))
        .unwrap_or_else(|| window.scale_factor() * 100. / app.get_effective_zoom() as f32)
}

fn apply_zoom(app: &Trial) {
    use slint::platform::WindowEvent;
    let window = app.window();
    let size = window.size();
    if size.width == 0 || size.height == 0 || window.is_minimized() {
        return;
    }
    // Limit only magnification. The minimum layout still needs 960 by 600
    // logical pixels, even if the user selected 150% in a smaller window.
    let base = system_scale(app);
    let fit =
        ((size.width as f32 / 960.).min(size.height as f32 / 600.) * 100. / base).floor() as i32;
    let effective = app.get_app_zoom().min(fit.max(100));
    app.set_effective_zoom(effective);
    let scale = base * effective as f32 / 100.;
    if (scale - window.scale_factor()).abs() < 0.0001 {
        return;
    }
    window.dispatch_event(WindowEvent::ScaleFactorChanged {
        scale_factor: scale,
    });
    window.dispatch_event(WindowEvent::Resized {
        size: size.to_logical(scale),
    });
    window.request_redraw();
}

// The platform delivers a size or monitor change after the Winit event filter.
// Recalculate once it has installed the new DPI and physical dimensions.
pub fn schedule_zoom(app: &Trial) {
    let weak = app.as_weak();
    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
        if let Some(app) = weak.upgrade() {
            apply_zoom(&app);
        }
    });
}

pub fn attach_zoom(app: &Trial) {
    let weak = app.as_weak();
    app.on_apply_zoom(move |percent| {
        if let Some(app) = weak.upgrade().filter(|_| supported_zoom(percent)) {
            app.set_app_zoom(percent);
            schedule_zoom(&app);
        }
    });
}

pub(crate) fn view_path() -> Option<PathBuf> {
    #[cfg(windows)]
    let config = PathBuf::from(env::var_os("APPDATA")?);
    #[cfg(not(windows))]
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".config")))?;
    config
        .is_absolute()
        .then(|| config.join("com.lakomics.desktop/native-asset-view-v1.json"))
}

const SHELF_MODES: [(&str, super::ShelfMode); 4] = [
    ("flat", super::ShelfMode::Flat),
    ("model", super::ShelfMode::Model),
    ("books", super::ShelfMode::Books),
    ("spines", super::ShelfMode::Spines),
];

// Status and rating filters start cleared, so only the layout is stored.
fn shelf_settings(app: &Trial) -> Value {
    let m = app.global::<super::ShelfMemory>();
    let shelf = |mode, size: i32, group: i32, order: super::ShelfOrder| {
        let name = SHELF_MODES.iter().find(|(_, known)| *known == mode);
        json!({"mode": name.map(|(name, _)| name), "size": size, "group": group,
            "sort": order.sort, "reversed": order.reversed})
    };
    json!({
        "manga": shelf(m.get_manga_mode(), 0, 0, m.get_manga_order()),
        "game": shelf(m.get_game_mode(), m.get_game_size(), m.get_game_group(), m.get_game_order()),
        "film": shelf(m.get_film_mode(), m.get_film_size(), m.get_film_group(), m.get_film_order()),
        "av": shelf(m.get_av_mode(), m.get_av_size(), m.get_cast_group(), m.get_av_order()),
    })
}

// Accept only what each tab offers. A missing or unknown choice keeps the default.
fn load_shelves(app: &Trial, saved: &Value) {
    use super::ShelfMode::{Books, Flat, Model, Spines};
    let m = app.global::<super::ShelfMemory>();
    let mode = |tab: &str, offered: &[super::ShelfMode]| {
        let name = saved[tab]["mode"].as_str()?;
        let (_, mode) = SHELF_MODES.iter().find(|(known, _)| *known == name)?;
        offered.contains(mode).then_some(*mode)
    };
    let pick = |tab: &str, key: &str, offered: &[i32]| {
        let value = i32::try_from(saved[tab][key].as_i64()?).ok()?;
        offered.contains(&value).then_some(value)
    };
    let order = |tab: &str| {
        Some(super::ShelfOrder {
            sort: pick(tab, "sort", &[0, 1, 2, 3, 4])?,
            reversed: saved[tab]["reversed"] == true,
            rating: 0,
        })
    };
    if let Some(v) = mode("manga", &[Books, Flat, Model]) {
        m.set_manga_mode(v);
    }
    if let Some(v) = mode("game", &[Spines, Flat, Model]) {
        m.set_game_mode(v);
    }
    if let Some(v) = mode("film", &[Spines, Flat]) {
        m.set_film_mode(v);
    }
    if let Some(v) = mode("av", &[Spines, Flat, Model]) {
        m.set_av_mode(v);
    }
    if let Some(v) = pick("game", "size", &[0, 1, 2]) {
        m.set_game_size(v);
    }
    if let Some(v) = pick("film", "size", &[0, 1, 2, 3]) {
        m.set_film_size(v);
    }
    if let Some(v) = pick("av", "size", &[0, 1, 2, 3]) {
        m.set_av_size(v);
    }
    if let Some(v) = order("manga") {
        m.set_manga_order(v);
    }
    if let Some(v) = order("game") {
        m.set_game_order(v);
    }
    if let Some(v) = order("film") {
        m.set_film_order(v);
    }
    if let Some(v) = order("av") {
        m.set_av_order(v);
    }
    // Release-year groups need the release-date order.
    if let Some(v) = pick("game", "group", &[0, 1, 2]) {
        m.set_game_group(if v == 2 && m.get_game_order().sort != 1 {
            0
        } else {
            v
        });
    }
    if let Some(v) = pick("film", "group", &[0, 3, 4]) {
        m.set_film_group(v);
    }
    if let Some(v) = pick("av", "group", &[0, 5]) {
        m.set_cast_group(v);
    }
}

// Store explicit view choices only. Opening a saved day temporarily changes
// sort and duration. Searches stay session-local. Persist masking and the
// rating filter only when the user has opted in.
fn view_settings(app: &Trial) -> Value {
    let manga = app.global::<super::Comics>();
    let mut view = json!({
        "theme":if app.global::<super::Graphite>().get_light() {"light"} else {"dark"},
        "mangaRtl": manga.get_rtl(),
        "mangaBookmarkSource": manga.get_bookmark_source(),
        "mangaSpread": manga.get_spread(),
        "mangaCoverSingle": manga.get_cover_single(),
        "mangaMargin": manga.get_margin_preset(),
        "mangaGap": manga.get_gap_preset(),
        "appZoom": app.get_app_zoom(),
        "motionChoice": app.get_motion_choice(),
        "caseSounds": app.get_case_sounds(),
        "idleWork": app.get_idle_work(),
        "hoverPlayback": app.get_hover_playback(),
        "archiveColumns": app.global::<super::Archive>().get_columns(),
        "archiveMasonry": app.global::<super::Archive>().get_masonry(),
        "archiveCaptions": app.global::<super::Archive>().get_captions(),
        "archiveList": app.global::<super::Archive>().get_list_view(),
        "collectionMangaColumns": app.get_manga_columns(),
        "collectionGameColumns": app.get_game_columns(),
        "collectionFilmColumns": app.get_film_columns(),
        "collectionAvColumns": app.get_av_columns(),
        "collectionShelfSparse": app.get_shelf_sparse(),
        "collectionShelves": shelf_settings(app),
        "columns": app.get_columns(),
        "justified": app.get_justified(),
        "groupDates": app.get_groups(),
        "sort": app.get_preferred_sort(),
        "duration": app.get_preferred_duration(),
        "info": app.get_preferred_info(),
        "peopleLayout":true,
        "lovedPeople":app.global::<super::SeriesHub>().get_loved().as_str(),
        "assetStars":app.global::<super::InspectorData>().get_ratings().as_str(),
        "sidebarLibrary": library_key(app),
        "recentLibrary":app.get_library_location().as_str(),
        "metadataFolder": app.global::<super::PcTools>().get_recent_folder().as_str(),
        "openedFolders": app.global::<super::IndexTree>().get_opened_folders().iter()
            .map(|id| id.to_string()).collect::<Vec<_>>(),
        "closedAlbums": app.global::<super::IndexTree>().get_closed_albums().iter()
            .map(|id| id.to_string()).collect::<Vec<_>>(),
        "sidebarWidth": app.get_sidebar_width().round() as i32,
        "collapsed": app.get_collapsed(),
        "recentDestinations": app.get_recent_destinations().iter()
            .map(|key| key.to_string()).collect::<Vec<_>>(),
        "postponedGroups": app.global::<super::Discovery>().get_postponed_keys().iter()
            .map(|key| key.to_string()).collect::<Vec<_>>()
    });
    if app.get_remember_modes() {
        view["modes"] =
            json!({"privacyMode":app.get_private_mode(),"nsfwFilter":app.get_safe_only()});
    }
    view
}

fn load_view(app: &Trial, path: &Path) {
    let Ok(bytes) = fs::read(path) else { return };
    let Ok(view) = serde_json::from_slice::<Value>(&bytes) else {
        return;
    };
    app.global::<super::Graphite>()
        .set_light(view["theme"] == "light");
    let modes = &view["modes"];
    app.set_remember_modes(modes.is_object());
    if modes.is_object() {
        app.set_private_mode(modes["privacyMode"] == true);
        app.set_safe_only(modes["nsfwFilter"] == true);
    }
    if let Some(keys) = view["recentDestinations"].as_array() {
        let keys = keys
            .iter()
            .filter_map(Value::as_str)
            .filter(|key| key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()))
            .take(super::find::SAVED_LIMIT)
            .map(slint::SharedString::from)
            .collect::<Vec<_>>();
        app.set_recent_destinations(slint::ModelRc::new(slint::VecModel::from(keys)));
    }
    if let Some(keys) = view["postponedGroups"].as_array() {
        let keys = keys
            .iter()
            .filter_map(Value::as_str)
            .filter(|key| key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(slint::SharedString::from)
            .collect::<Vec<_>>();
        app.global::<super::Discovery>()
            .set_postponed_keys(slint::ModelRc::new(slint::VecModel::from(keys)));
    }
    if view["sidebarLibrary"].as_str() == Some(library_key(app).as_str()) {
        if let Some(ids) = view["lovedPeople"].as_str() {
            app.global::<super::SeriesHub>().set_loved(ids.into());
        }
        if let Some(scores) = view["assetStars"].as_str() {
            app.global::<super::InspectorData>()
                .set_ratings(scores.into());
        }
        if let Some(folder) = view["metadataFolder"].as_str() {
            app.global::<super::PcTools>()
                .set_recent_folder(folder.into());
        }
        let ids = |field: &str| {
            let values = view[field]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|id| !id.is_empty())
                .map(slint::SharedString::from)
                .collect::<Vec<_>>();
            slint::ModelRc::new(slint::VecModel::from(values))
        };
        let tree = app.global::<super::IndexTree>();
        tree.set_opened_folders(ids("openedFolders"));
        tree.set_closed_albums(ids("closedAlbums"));
    }
    let number = |key: &str, min: i32, max: i32| {
        i32::try_from(view[key].as_i64()?)
            .ok()
            .filter(|v| (min..=max).contains(v))
    };
    let manga = app.global::<super::Comics>();
    if let Some(source) = number("mangaBookmarkSource", 3, 5) {
        manga.set_bookmark_source(source);
    }
    if let Some(rtl) = view["mangaRtl"].as_bool() {
        manga.set_rtl(rtl);
    }
    if let Some(spread) = view["mangaSpread"].as_bool() {
        manga.set_spread(spread);
    }
    if let Some(single) = view["mangaCoverSingle"].as_bool() {
        manga.set_cover_single(single);
    }
    if let Some(margin) = number("mangaMargin", 0, 2) {
        manga.set_margin_preset(margin);
    }
    if let Some(gap) = number("mangaGap", 0, 2) {
        manga.set_gap_preset(gap);
    }
    if let Some(percent) = number("appZoom", 80, 150).filter(|value| supported_zoom(*value)) {
        app.set_app_zoom(percent);
    }
    if let Some(choice) = number("motionChoice", 0, 2) {
        app.set_motion_choice(choice);
    }
    if let Some(enabled) = view["caseSounds"].as_bool() {
        app.set_case_sounds(enabled);
    }
    if let Some(enabled) = view["idleWork"].as_bool() {
        app.set_idle_work(enabled);
    }
    if let Some(enabled) = view["hoverPlayback"].as_bool() {
        app.set_hover_playback(enabled);
    }
    let archive = app.global::<super::Archive>();
    if let Some(columns) = number("archiveColumns", 2, 8) {
        archive.set_columns(columns);
    }
    if let Some(on) = view["archiveMasonry"].as_bool() {
        archive.set_masonry(on);
    }
    if let Some(on) = view["archiveCaptions"].as_bool() {
        archive.set_captions(on);
    }
    if let Some(on) = view["archiveList"].as_bool() {
        archive.set_list_view(on);
    }
    if let Some(columns) = number("collectionMangaColumns", 5, 12) {
        app.set_manga_columns(columns);
    }
    if let Some(columns) = number("collectionGameColumns", 5, 12) {
        app.set_game_columns(columns);
    }
    if let Some(columns) = number("collectionFilmColumns", 5, 12) {
        app.set_film_columns(columns);
    }
    if let Some(columns) = number("collectionAvColumns", 5, 12) {
        app.set_av_columns(columns);
    }
    if let Some(on) = view["collectionShelfSparse"].as_bool() {
        app.set_shelf_sparse(on);
    }
    load_shelves(app, &view["collectionShelves"]);
    if let Some(columns) = number("columns", 3, 12) {
        app.set_columns(columns);
    }
    if let Some(justified) = view["justified"].as_bool() {
        app.set_justified(justified);
    }
    if let Some(groups) = view["groupDates"].as_bool() {
        app.set_groups(groups);
    }
    if let Some(sort) = number("sort", 0, 3) {
        app.set_preferred_sort(sort);
        app.set_sort_mode(sort);
        app.set_oldest(sort == 1);
    }
    if let Some(duration) = number("duration", 0, 4) {
        app.set_preferred_duration(duration);
        app.set_duration_filter(duration);
    }
    if let Some(open) = view["info"]
        .as_bool()
        .filter(|_| view["peopleLayout"] == true)
    {
        app.set_preferred_info(open);
        app.set_info_open(open);
    }
    if let Some(width) = number("sidebarWidth", 176, 320) {
        app.set_sidebar_width(width as f32);
    }
    if let Some(collapsed) = view["collapsed"].as_bool() {
        app.set_collapsed(collapsed);
    }
}

fn save_view(app: &Trial, path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let staging = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&staging, view_settings(app).to_string())?;
    fs::rename(staging, path)
}

// A shelf choice reaches the file at once, so a crash or a forced update does
// not lose it. Dragging the size slider still writes once.
pub fn keep_shelves(app: &Trial, path: &Path) {
    let (weak, path) = (app.as_weak(), path.to_owned());
    let timer = slint::Timer::default();
    app.global::<super::ShelfMemory>().on_keep(move || {
        let (weak, path) = (weak.clone(), path.clone());
        let delay = std::time::Duration::from_millis(400);
        timer.start(slint::TimerMode::SingleShot, delay, move || {
            let Some(app) = weak.upgrade() else { return };
            if let Err(error) = save_view(&app, &path) {
                eprintln!("Could not save gallery view settings: {error}");
            }
        });
    });
}

pub fn check_branches(app: &Trial, path: &Path) {
    let tree = app.global::<super::IndexTree>();
    let before = view_settings(app);
    save_view(app, path).unwrap();
    tree.set_opened_folders(Default::default());
    tree.set_closed_albums(Default::default());
    load_view(app, path);
    assert_eq!(view_settings(app), before);
}

pub fn check_view(app: &Trial, path: &Path) {
    // Use the layout, zoom and sort chosen earlier by the desktop driver.
    let old = (
        app.get_private_mode(),
        app.get_safe_only(),
        app.get_remember_modes(),
    );
    app.set_remember_modes(true);
    app.set_private_mode(true);
    app.set_safe_only(true);
    app.set_game_columns(7);
    app.set_manga_columns(10);
    let shelves = shelf_settings(app);
    let chosen = json!({
        "manga": {"mode":"model","size":0,"group":0,"sort":3,"reversed":true},
        "game": {"mode":"flat","size":2,"group":2,"sort":1,"reversed":true},
        "film": {"mode":"flat","size":3,"group":4,"sort":4,"reversed":false},
        "av": {"mode":"spines","size":0,"group":5,"sort":2,"reversed":true},
    });
    load_shelves(app, &chosen);
    assert_eq!(shelf_settings(app), chosen);
    let expected = view_settings(app);
    save_view(app, path).unwrap();
    load_shelves(app, &shelves);
    app.set_recent_destinations(Default::default());
    app.global::<super::Comics>().set_bookmark_source(3);
    app.global::<super::Comics>().set_rtl(true);
    app.global::<super::Comics>().set_spread(false);
    app.global::<super::Graphite>().set_light(false);
    app.set_private_mode(false);
    app.set_safe_only(false);
    app.set_remember_modes(false);
    app.set_app_zoom(90);
    app.set_motion_choice((app.get_motion_choice() + 1) % 3);
    app.set_case_sounds(!app.get_case_sounds());
    app.set_idle_work(!app.get_idle_work());
    app.set_hover_playback(!app.get_hover_playback());
    let archive = app.global::<super::Archive>();
    archive.set_columns(5);
    archive.set_masonry(true);
    archive.set_captions(false);
    archive.set_list_view(false);
    app.set_game_columns(8);
    app.set_manga_columns(8);
    app.set_columns(6);
    app.set_justified(false);
    app.set_preferred_sort(0);
    app.set_sort_mode(0);
    app.set_oldest(false);
    load_view(app, path);
    assert_eq!(view_settings(app), expected);
    // A choice the tab does not offer keeps the current one.
    load_shelves(
        app,
        &json!({"film":{"mode":"model","size":9,"group":1,"sort":7}}),
    );
    assert_eq!(shelf_settings(app), chosen);
    load_shelves(app, &shelves);
    assert!(app.get_private_mode() && app.get_safe_only() && app.get_remember_modes());
    app.set_remember_modes(false);
    assert!(view_settings(app).get("modes").is_none());
    app.set_private_mode(old.0);
    app.set_safe_only(old.1);
    app.set_remember_modes(old.2);
    assert!(app.get_oldest() && app.get_sort_mode() == 1);
}

fn saved_size(path: &Path) -> Option<LogicalSize> {
    let value = fs::read_to_string(path).ok()?;
    let (w, h) = value.trim().split_once(' ')?;
    Some(LogicalSize::new(
        w.parse::<u32>().ok()? as f32,
        h.parse::<u32>().ok()? as f32,
    ))
}

pub fn restore(app: &Trial, library: bool) {
    let Ok(exe) = env::current_exe() else { return };
    let view = if library { view_path() } else { None };
    if let Some(path) = &view {
        app.set_preferred_info(true);
        app.set_info_open(true);
        load_view(app, path);
        keep_shelves(app, path);
        let picks = path.with_file_name(format!("native-picks-{}.json", library_key(app)));
        app.set_pick_settings(picks.to_string_lossy().as_ref().into());
    }
    restore_window(app, &exe.with_file_name("gallery-window-size.txt"), view);
    if app.get_app_zoom() != 100 {
        schedule_zoom(app);
    }
}

pub fn restore_from(app: &Trial, path: &Path) {
    restore_window(app, path, None);
}

/// Work that has to end before the window may close: a name for the log and a
/// label for the user. Labels stay general because private mode may be on.
pub(crate) fn unfinished(app: &Trial) -> Option<(&'static str, &'static str)> {
    let connection = app.global::<super::Connection>();
    let secrets = app.global::<super::Secrets>();
    let comics = app.global::<super::Comics>();
    let metadata = app.global::<super::Metadata>();
    let board = app.global::<super::Board>();
    [
        (
            app.global::<super::PcTools>().get_busy(),
            "tools",
            "설정 저장",
        ),
        (
            connection.get_busy() || connection.get_running(),
            "server",
            "서버 작업",
        ),
        (
            secrets.get_pending() || app.global::<super::Vault>().get_busy(),
            "vault",
            "보관 내용 저장",
        ),
        (
            secrets.get_dirty() && !secrets.get_read_only_note(),
            "secret-draft",
            "보관 내용 저장",
        ),
        (
            app.global::<super::Archive>().get_saving(),
            "archive",
            "서고 작업",
        ),
        (comics.get_saving(), "comics", "망가 저장"),
        (comics.get_schedule_busy(), "comics-schedule", "망가 갱신"),
        (comics.get_policy_busy(), "comics-policy", "망가 표시 설정"),
        (comics.get_tools_busy(), "comics-tools", "망가 관리 작업"),
        (comics.get_review_busy(), "comics-review", "망가 검토"),
        (comics.get_local_busy(), "comics-local", "망가 파일 작업"),
        (
            app.global::<super::AssetActions>().get_saving(),
            "assets",
            "에셋 저장",
        ),
        (
            app.global::<super::Organizer>().get_saving(),
            "organizer",
            "정리 저장",
        ),
        (
            app.global::<super::Promotion>().get_saving(),
            "promotion",
            "캐릭터 저장",
        ),
        (
            app.global::<super::Discovery>().get_saving(),
            "discovery",
            "캐릭터 저장",
        ),
        (
            app.global::<super::SeriesHub>().get_saving(),
            "series",
            "작품 폴더 저장",
        ),
        (
            app.global::<super::Management>().get_saving(),
            "management",
            "폴더 저장",
        ),
        (
            app.global::<super::Transfer>().get_saving(),
            "transfer",
            "이미지 이동",
        ),
        (metadata.get_saving(), "metadata", "출처 정보 저장"),
        (metadata.get_editing(), "metadata-draft", "출처 정보 편집"),
        (app.get_folder_saving(), "folder", "폴더 저장"),
        (
            app.get_board_open() && (board.get_dirty() || board.get_busy()),
            "board",
            "메모 저장",
        ),
        (app.get_memo_pending(), "memo", "메모 저장"),
    ]
    .into_iter()
    .find_map(|(busy, name, label)| busy.then_some((name, label)))
}

fn restore_window(app: &Trial, path: &Path, view: Option<PathBuf>) {
    let size = saved_size(path).unwrap_or(LogicalSize::new(1280., 800.));
    #[cfg(windows)]
    let size = if let Some(limit) = work_area() {
        LogicalSize::new(size.width.min(limit.width), size.height.min(limit.height))
    } else {
        size
    };
    app.window().set_size(LogicalSize::new(
        size.width.clamp(960., 7680.),
        size.height.clamp(600., 4320.),
    ));
    // Capture the client size and DPI before the backend hides its native window.
    let path = path.to_owned();
    let weak = app.as_weak();
    app.window().on_close_requested(move || {
        if let Some(app) = weak.upgrade() {
            save(&app, &path);
            if let Some(path) = &view {
                if let Err(error) = save_view(&app, path) {
                    eprintln!("Could not save gallery view settings: {error}");
                }
            }
            #[cfg(feature = "home-account")]
            if crate::pc_tools::system::forced() {
                crate::pc_tools::system::closing();
                return CloseRequestResponse::HideWindow;
            }
            if let Some((name, _)) = unfinished(&app) {
                #[cfg(all(windows, feature = "home-account"))]
                super::error_log::note(&format!("종료 보류 ({name})"));
                match name {
                    "secret-draft" => app.global::<super::Secrets>().invoke_act("save".into(), 0),
                    "archive" => {
                        let archive = app.global::<super::Archive>();
                        if archive.get_opened() && !app.get_private_mode() {
                            archive.set_message("서고 작업이 끝나면 창을 닫을 수 있습니다.".into());
                        }
                    }
                    "board" if !app.get_private_mode() => {
                        app.invoke_board_navigate(-2);
                    }
                    "memo" => app.invoke_close_memos(),
                    _ => {}
                }
                return CloseRequestResponse::KeepWindowShown;
            }
            #[cfg(feature = "home-account")]
            if crate::pc_tools::system::hide_on_close(&app)
                || crate::pc_tools::jobs_running(&app)
                || !crate::pc_tools::switch::complete(&app)
            {
                return CloseRequestResponse::KeepWindowShown;
            }
        }
        #[cfg(feature = "home-account")]
        crate::pc_tools::system::closing();
        CloseRequestResponse::HideWindow
    });
}

pub fn save(app: &Trial, path: &Path) {
    let window = app.window();
    if window.is_minimized() || window.is_maximized() || window.is_fullscreen() {
        return;
    }
    let size = window.size().to_logical(system_scale(app));
    let _ = fs::write(path, format!("{:.0} {:.0}\n", size.width, size.height));
}

#[cfg(windows)]
pub fn reduced_motion() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(
            action: u32,
            param: u32,
            value: *mut std::ffi::c_void,
            flags: u32,
        ) -> i32;
    }
    let mut enabled = 1i32;
    // SPI_GETCLIENTAREAANIMATION writes a BOOL into caller-owned memory.
    unsafe {
        SystemParametersInfoW(0x1042, 0, (&mut enabled as *mut i32).cast(), 0);
    }
    enabled == 0
}

#[cfg(windows)]
fn work_area() -> Option<LogicalSize> {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut c_void, flags: u32) -> i32;
        fn GetDpiForSystem() -> u32;
        fn AdjustWindowRectExForDpi(
            rect: *mut Rect,
            style: u32,
            menu: i32,
            extended: u32,
            dpi: u32,
        ) -> i32;
    }

    const SPI_GETWORKAREA: u32 = 0x30;
    const WS_OVERLAPPEDWINDOW: u32 = 0x00cf0000;
    let mut area = Rect::default();
    let mut frame = Rect::default();
    // SAFETY: Both query functions fill caller-owned RECTs synchronously. No
    // position is restored, so use the primary work area and system DPI.
    let dpi = unsafe {
        let dpi = GetDpiForSystem();
        if dpi == 0
            || SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut Rect).cast(), 0) == 0
            || AdjustWindowRectExForDpi(&mut frame, WS_OVERLAPPEDWINDOW, 0, 0, dpi) == 0
        {
            return None;
        }
        dpi
    };
    let logical = 96. / dpi as f32;
    Some(LogicalSize::new(
        ((area.right - area.left - (frame.right - frame.left)) as f32 * logical).floor(),
        ((area.bottom - area.top - (frame.bottom - frame.top)) as f32 * logical).floor(),
    ))
}
