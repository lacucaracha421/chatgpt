#![cfg_attr(windows, windows_subsystem = "windows")]

mod audio;
#[cfg(feature = "home-account")]
mod automation;
#[cfg(feature = "home-account")]
mod background;
mod bench;
mod calendar;
mod comics;
mod finance;
mod link_vault;
mod note_board;
#[cfg(feature = "home-account")]
mod pc_tools;
#[cfg(feature = "home-account")]
mod server;
use home::board;
#[cfg(feature = "home-account")]
mod archive;
mod artist_data;
mod artists;
mod asset_actions;
mod captions;
mod desktop_check;
mod details;
mod discovery;
mod drop_preview;
#[cfg(all(windows, feature = "home-account"))]
mod error_log;
mod find;
mod gallery;
mod home;
mod home_album;
mod home_covers;
mod home_discovery;
mod home_ledger;
mod home_notes;
mod home_picks;
mod home_review;
mod index_tree;
mod inspect;
mod layout;
mod library;
mod live;
mod load_bench;
mod loader;
mod media;
mod organizer;
mod pc_check;
#[cfg(feature = "home-account")]
mod performers;
mod places;
mod promotion;
mod recovery;
mod rediscover;
mod related;
mod release_hub;
mod releases;
mod resume;
mod selection;
mod thumb_cache;
#[cfg(not(windows))]
mod video;
#[cfg(windows)]
#[path = "embedded_video.rs"]
mod video;
mod viewer_actions;
mod window_state;
#[cfg(feature = "home-account")]
mod work_editor;
mod works;

use slint::ComponentHandle;
use std::path::PathBuf;
mod scenario;

slint::slint! { #[edition = "1.19"] export { Archive, ArchiveTile, ArchiveNav, ArchiveSlot, ArchiveTag, ArchiveCrumb, ArchiveSibling, Av, AvRow, AvField, Graphite, PcTools, ToolRow, Connection, Automation, RecognitionRow, VerdictRow, RefreshTask, BroadFallbackRow, Comics, ComicLink, ComicTile, ReviewPair, ReviewTitle, MangaLink, VideoControls, CharacterLink, Classification, ClassPerson, Promotion, PromotionTile, HomeDiscovery, HomeDiscoveryItem, LinkChoice, Discovery, DiscoveryTile, Organizer, OrganizeOption, ProposalCard, StyleImage, Recovery, RecoveryRow, Similarity, TrashHub, TrashItem, SeriesHub, SeriesCard, SeriesOption, RosterRow, ArtistHub, ArtistSource, ArtistLink, ViewerActions, ViewerLine, AssetActions, Management, Transfer, Metadata, InspectorData, WorkLink, Board, Vault, Secrets, SecretRow, SecretField, LinkVault, WebLink, NoteTitle, NoteUI, NoteTask, NoteTile, NoteScope, Finance, FinanceRow, Trial, ReviewState, Clips, ClipTile, AlbumCard, AlbumLine, CardIndex, CardSeries, Packs, PackChoice, MangaPick, Tile, Day, Detail, Folder, TreeRow, IndexTree, Group, Facts, MatchRow, PostImage, TagChip, TagFilter, CalendarDay, DayPreview, AttentionRow, ReleaseRow, ReleaseHub, ReleaseCard, BookRun, VolumeTile, WorkSection, WorkPosition, WorkTile, WorkInfo, WorkFact, ShelfMemory, ShelfMode, ShelfOrder, WorkEdit, WorkEntry, FavoriteHub, AvJacket, AvInbox, AvInboxItem, AvInboxRow, MonthView, HomeAction } from "src/ui.slint"; }

#[cfg(windows)]
fn pretendard(weight: &str) -> Option<PathBuf> {
    let name = format!("Pretendard-{weight}.ttf");
    [
        ("LOCALAPPDATA", "Microsoft/Windows/Fonts"),
        ("WINDIR", "Fonts"),
    ]
    .into_iter()
    .filter_map(|(key, sub)| Some(PathBuf::from(std::env::var_os(key)?).join(sub).join(&name)))
    .find(|p| p.is_absolute() && p.is_file())
}

#[cfg(windows)]
fn register_typefaces(app: &Trial) {
    let adapter = i_slint_core::window::WindowInner::from_pub(app.window()).window_adapter();
    for weight in [
        "Regular",
        "Medium",
        "SemiBold",
        "Bold",
        "ExtraBold",
        "Black",
    ] {
        if let Some(path) = pretendard(weight) {
            if let Err(err) = adapter.renderer().register_font_from_path(&path) {
                eprintln!("Pretendard {weight}: {err}");
            }
        }
    }
}

/// The package version rarely changes, so the file date tells builds apart.
fn version() -> String {
    let built = std::env::current_exe()
        .and_then(|exe| exe.metadata()?.modified())
        .map(|at| {
            chrono::DateTime::<chrono::Local>::from(at)
                .format(" · %Y-%m-%d %H:%M 빌드")
                .to_string()
        });
    format!("{}{}", env!("CARGO_PKG_VERSION"), built.unwrap_or_default())
}

fn main() -> Result<(), slint::PlatformError> {
    #[cfg(all(windows, feature = "home-account"))]
    let _log = error_log::attach();
    #[cfg(feature = "home-account")]
    let Some(arguments) = pc_tools::switch::startup(std::env::args_os().skip(1).collect()) else {
        return Ok(());
    };
    #[cfg(feature = "home-account")]
    let mut args = arguments.into_iter().peekable();
    #[cfg(not(feature = "home-account"))]
    let mut args = std::env::args_os().skip(1).peekable();
    #[cfg(feature = "home-account")]
    if args.peek().is_some_and(|arg| arg == "--somi-worker") {
        return app_lib::library::native_manga::run_somi_worker()
            .map_err(|_| slint::PlatformError::Other("Somi worker unavailable".into()));
    }
    #[cfg(feature = "home-account")]
    if args.peek().is_some_and(|arg| arg == "--migrate") {
        args.next();
        let root = PathBuf::from(args.next().expect("absolute library directory"));
        app_lib::library::Library::migrate_database(&root)
            .map_err(|error| slint::PlatformError::Other(format!("Migration failed: {error}")))?;
        return Ok(());
    }
    if args.peek().is_some_and(|arg| arg == "--prepare-collection") {
        args.next();
        let root = PathBuf::from(args.next().expect("absolute library directory"));
        return works::previews::prepare_all(&root).map_err(slint::PlatformError::Other);
    }
    let app = Trial::new()?;
    #[cfg(windows)]
    register_typefaces(&app);
    app.set_app_version(version().into());
    #[cfg(all(windows, feature = "home-account"))]
    if let Some(folder) = error_log::path().and_then(|p| Some(p.parent()?.to_owned())) {
        app.set_has_error_log(folder.is_dir());
        app.on_open_error_log(move || {
            let _ = archive::launch(&folder.to_string_lossy(), false);
        });
    }
    window_state::attach_zoom(&app);
    let weak = app.as_weak();
    app.global::<VideoControls>().on_expand(move |expand| {
        if let Some(app) = weak.upgrade() {
            app.window().set_fullscreen(expand);
            app.global::<VideoControls>()
                .set_expanded(app.window().is_fullscreen());
        }
    });
    index_tree::attach(&app);
    selection::attach(&app);
    related::bind_filters(&app);
    #[cfg(windows)]
    app.set_system_reduced_motion(window_state::reduced_motion());
    #[cfg(windows)]
    let decoder = if args.peek().is_some_and(|arg| arg == "--video-decoder") {
        args.next();
        match args
            .next()
            .and_then(|arg| arg.into_string().ok())
            .as_deref()
        {
            Some("balanced") => lite_player::VideoDecoder::Balanced,
            Some("d3d11va-copy") => lite_player::VideoDecoder::D3d11,
            Some("nvdec-copy") => lite_player::VideoDecoder::NvdecCopy,
            Some("nvdec") => lite_player::VideoDecoder::Nvdec,
            Some("no") => lite_player::VideoDecoder::Software,
            _ => return Err(slint::PlatformError::Other(
                "Expected balanced, d3d11va-copy, nvdec-copy, nvdec or no after --video-decoder"
                    .into(),
            )),
        }
    } else {
        lite_player::VideoDecoder::Nvdec
    };
    let mode = args.next();
    let mode = mode.as_ref().and_then(|arg| arg.to_str());
    if matches!(mode, None | Some("--library" | "--fixture")) {
        inspect::bind_clipboard(&app, inspect::system_copy);
        if mode == Some("--library") {
            if let Some(root) = args.peek() {
                app.set_library_location(root.to_string_lossy().as_ref().into());
            }
        }
        window_state::restore(&app, mode == Some("--library"));
        drop_preview::attach(&app);
    } else {
        app.window().set_size(slint::LogicalSize::new(1280., 800.));
    }
    if mode == Some("--scroll-bench") {
        bench::continuous(&app, args.next().expect("fresh benchmark directory").into());
        return app.run();
    }
    if matches!(mode, Some("--library" | "--library-check")) {
        let root = PathBuf::from(args.next().expect("absolute library directory"));
        let writable = cfg!(feature = "home-account") && mode == Some("--library");
        for flag in args {
            if flag == "--edit-memos" {
                app.set_allow_memo_edit(writable);
            }
            if flag == "--edit-manga" {
                app.global::<Comics>().set_editable(writable);
            }
            if flag == "--sync-server" {
                app.set_server_enabled(writable);
            }
            if flag == "--edit-assets" {
                app.set_allow_asset_edit(writable);
            }
        }
        #[cfg(feature = "home-account")]
        let _system = (mode == Some("--library")).then(|| pc_tools::system::start(&app));
        app.set_auto_assets(writable && app.get_allow_asset_edit());
        app.set_server_enabled(app.get_server_enabled() && app.get_allow_asset_edit());
        #[cfg(windows)]
        let _playback = video::attach(&app, None, decoder);
        return live::run(&app, root, mode == Some("--library-check"));
    }
    let fixture = match mode {
        Some("--bench" | "--fixture") => {
            Some(PathBuf::from(args.next().expect("fixture directory")))
        }
        _ => std::env::current_exe().ok().and_then(|exe| {
            let path = exe.with_file_name("gallery-fixture-v2");
            path.join("thumbnail-1007.jpg").is_file().then_some(path)
        }),
    };
    let sound = std::env::current_exe()
        .unwrap()
        .with_file_name("gallery-sound.mp4");
    if mode == Some("--audio-check") {
        audio::check(&sound).expect("Audio check failed");
        println!("Four seconds of non-silent PCM decoded without opening a device");
        return Ok(());
    }
    app.set_has_sound(cfg!(windows) && sound.is_file());
    let clip = if app.get_has_sound() {
        sound
    } else {
        sound.with_file_name("gallery-clip.mp4")
    };
    #[cfg(windows)]
    // The two image-only probes own the rendering notifier themselves.
    let playback = (!matches!(mode, Some("--check" | "--bench")))
        .then(|| video::attach(&app, Some(clip), decoder));
    #[cfg(not(windows))]
    let _playback = video::attach(&app, clip);
    gallery::sample(&app, fixture, mode == Some("--bench"));
    match mode {
        Some("--desktop-check") => {
            app.invoke_show_home(Default::default());
            desktop_check::run(&app, args.next().expect("snapshot folder").into())
        }
        Some("--check") => scenario::run(&app, args.next().expect("snapshot folder").into()),
        Some("--pc-check") => pc_check::run(&app, args.next().expect("snapshot folder").into()),
        Some("--resume-check") => resume::run(
            &app,
            args.next().expect("snapshot folder").into(),
            #[cfg(windows)]
            playback.as_ref().unwrap(),
        ),
        Some("--bench") => bench::run(&app, args.next().expect("report folder").into()),
        _ => app.invoke_show_home(Default::default()),
    }
    app.run()
}
