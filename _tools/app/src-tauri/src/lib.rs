mod activities;
mod archive;
mod brave_link;
mod card_cutouts;
mod catalog_source;
mod catalog_transport;
mod kone_sef;
mod kone_transport;
mod somi;
mod cloud;
mod collectible_cors;
mod commands;
mod link_preview;
mod exchange;
mod extension_api;
mod http_agent;
pub mod library;
pub mod perf_log;
mod performance;
mod motion;
mod window_size;
mod webview_memory;
mod single_instance;
mod workload;
mod auto_jobs;
pub use cloud::backfill::BackfillControlState;
pub use cloud::thumbnail_refresh::{
    refresh_cloud_thumbnails, CloudThumbnailRefreshOptions, CloudThumbnailRefreshReport,
};
#[cfg(test)]
mod catalog_source_tests;
mod manga_scans;
mod media_protocol;
mod media_protocol_queue;
mod media_protocol_timing;

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("Lakomics desktop supports Windows and Linux only");

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let instance_event = single_instance::claim();
    perf_log::init();
    let app_state = commands::AppState::default();
    let extension_runtime = extension_api::ExtensionRuntime::default();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(app_state.clone())
        .manage(library::nl_search_worker::Manager::default())
        .manage(library::av_portrait::AvPortraitState::default())
        .manage(library::av_stashdb::AvProfileState::default())
        .manage(extension_runtime.clone())
        .manage(catalog_transport::CatalogTransport::default())
        .manage(kone_transport::KoneTransport::default())
        .manage(somi::SomiState::default())
        .manage(library::catalog_update::CatalogUpdateState::default())
        .setup(move |app| {
            motion::create_main_window(app.handle())?;
            perf_log::setup(app.handle());
            if let Ok(cache) = app.path().app_cache_dir() {
                media_protocol::set_preview_disk_cache(cache.join("provider-previews-v1"));
            }
            workload::setup(app.handle())?;
            single_instance::listen(instance_event, app.handle());
            activities::setup(app.handle());
            if let Some(window) = app.get_webview_window("main") {
                window_size::restore(&window);
            }
            #[cfg(target_os = "linux")]
            if let Some(window) = app.get_webview_window("main") {
                window.with_webview(|webview| {
                    use webkit2gtk::{InputMethodContextExt, WebViewExt};
                    // Wry disables inline preedit for candidate-window positioning.
                    // Keep Korean composition visible inside the focused input instead.
                    if let Some(context) = webview.inner().input_method_context() {
                        context.set_enable_preedit(true);
                        use gtk::prelude::WidgetExt;
                        use std::{cell::Cell, rc::Rc};

                        let composing = Rc::new(Cell::new(false));
                        let active = composing.clone();
                        context.connect_preedit_started(move |_| active.set(true));
                        let active = composing.clone();
                        context.connect_preedit_finished(move |_| active.set(false));
                        let active = composing.clone();
                        context.connect_committed(move |_, _| active.set(false));

                        // WebKit cancels its composition before resetting IBus.
                        // With synchronous IBus that reset commits the same text
                        // again. Drain it before WebKit handles focus-moving input.
                        let active = composing.clone();
                        let input = context.clone();
                        webview.inner().connect_button_press_event(move |_, _| {
                            if active.replace(false) {
                                input.reset();
                            }
                            gtk::glib::Propagation::Proceed
                        });
                        let active = composing.clone();
                        let input = context.clone();
                        webview.inner().connect_key_press_event(move |_, event| {
                            if matches!(
                                event.keyval(),
                                gtk::gdk::keys::constants::Tab
                                    | gtk::gdk::keys::constants::ISO_Left_Tab
                            ) && active.replace(false)
                            {
                                input.reset();
                            }
                            gtk::glib::Propagation::Proceed
                        });
                        webview.inner().connect_focus_out_event(move |_, _| {
                            if composing.replace(false) {
                                context.reset();
                            }
                            gtk::glib::Propagation::Proceed
                        });
                    }
                })?;
            }
            manga_scans::start(app.handle().clone(), app_state.clone());
            // Tablet artist edits applied in the background refresh the UI.
            let artists_handle = app.handle().clone();
            library::artists::set_artists_changed_listener(move || {
                let _ = tauri::Emitter::emit(
                    &artists_handle,
                    library::artists::ARTISTS_CHANGED_EVENT,
                    (),
                );
            });
            // Mobile personal Collection edits applied in the background refresh the UI.
            let collections_handle = app.handle().clone();
            library::collection_personal_edits::set_collections_changed_listener(move || {
                manga_scans::wake();
                let _ =
                    tauri::Emitter::emit(&collections_handle, "library://collections-changed", ());
            });
            extension_api::start(
                app.handle().clone(),
                app_state.clone(),
                extension_runtime.clone(),
            );
            // File exchange (보내기/받기): native threads, so receiving continues in the tray.
            exchange::start(app.handle().clone());
            // Card cutouts (카드 누끼 만들기): one background job, gated by the workload rules.
            card_cutouts::start(app.handle().clone(), app_state.clone());
            // Private Vault: re-read the vault status only when drives are mounted or removed.
            let vault_handle = app.handle().clone();
            library::external_vault::start_mount_watcher(move || {
                let _ = tauri::Emitter::emit(
                    &vault_handle,
                    library::external_vault::VAULT_MOUNTS_CHANGED_EVENT,
                    (),
                );
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                match event {
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        if let Some(main) = window.app_handle().get_webview_window("main") {
                            window_size::remember(&main, true);
                        }
                        if workload::close_to_tray(window.app_handle()) {
                            api.prevent_close();
                        }
                    }
                    tauri::WindowEvent::Resized(_) => {
                        workload::window_visibility(
                            window.app_handle(),
                            !window.is_visible().unwrap_or(true)
                                || window.is_minimized().unwrap_or(false),
                        );
                        if let Some(main) = window.app_handle().get_webview_window("main") {
                            window_size::remember(&main, false);
                        }
                    }
                    tauri::WindowEvent::Focused(focused) => workload::activity(
                        window.app_handle(),
                        !window.is_visible().unwrap_or(true)
                            || window.is_minimized().unwrap_or(false),
                        *focused,
                    ),
                    _ => {}
                }
            }
            // Let the frontend flush pending note edits before destroying the window.
            if matches!(event, tauri::WindowEvent::Destroyed) && window.label() == "main" {
                if let Some(library) = window
                    .app_handle()
                    .state::<commands::AppState>()
                    .current_library()
                {
                    library.stop_character_scan();
                    library.stop_video_similarity_scan();
                    // ADR-0039: drop the Private Vault key on app exit.
                    library.lock_encrypted_vault();
                }
                library::external_vault::stop_mount_watcher();
                card_cutouts::stop();
                manga_scans::stop();
                window.app_handle().exit(0);
            }
        })
        .register_asynchronous_uri_scheme_protocol("lakomics", |context, request, responder| {
            // Windows의 WebView2는 프로토콜 핸들러를 UI 스레드에서 호출한다.
            // 썸네일 생성처럼 오래 걸리는 응답이 화면을 막지 않도록 워커 스레드로 돌린다.
            let state = context.app_handle().state::<commands::AppState>();
            let library = state.current_library();
            let range = request
                .headers()
                .get(tauri::http::header::RANGE)
                .and_then(|value| value.to_str().ok())
                .map(str::to_string);
            let origin = request
                .headers()
                .get(tauri::http::header::ORIGIN)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            let method = request.method().clone();
            let path = request.uri().path().to_string();
            // Record only route classes, never media identities or URLs.
            let route = path.trim_start_matches('/').split('/').next().unwrap_or("");
            let startup_route = if perf_log::startup_enabled() {
                match route {
                    "thumbnail" | "work-artwork-thumbnail" | "collection-source-thumbnail"
                    | "collection-cover-thumbnail" | "manga-cover" | "av-link-jacket"
                    | "igdb-image-preview" | "tmdb-image-preview" => Some(route.to_string()),
                    _ => None,
                }
            } else {
                None
            };
            let startup_requested = std::time::Instant::now();
            let mut timing = media_protocol_timing::MediaTiming::start(&path);
            tauri::async_runtime::spawn(async move {
                if let Some(timing) = timing.as_mut() {
                    timing.wait_started();
                }
                // Wait without occupying a blocking worker. Keep the permit inside the
                // blocking closure: dropping its JoinHandle cannot cancel a running read.
                let permit = media_protocol_queue::acquire(&path).await;
                let startup_permitted = std::time::Instant::now();
                if let Some(timing) = timing.as_mut() {
                    timing.permit_acquired();
                }
                tauri::async_runtime::spawn_blocking(move || {
                    let startup_worker = std::time::Instant::now();
                    let _permit = permit;
                    if let Some(timing) = timing.as_mut() {
                        timing.worker_started();
                    }
                    let serve = || {
                        media_protocol::media_response_with_range(
                            library.as_ref(),
                            &method,
                            &path,
                            range.as_deref(),
                        )
                    };
                    let mut response = match timing.as_mut() {
                        Some(timing) => timing.trace_serving(serve),
                        None => serve(),
                    };
                    collectible_cors::allow_cover_canvas(&mut response, origin.as_deref(), &path);
                    if let Some(route) = startup_route {
                        perf_log::startup_record("media.response", serde_json::json!({
                            "route": route,
                            "permitMs": startup_permitted.duration_since(startup_requested).as_secs_f64() * 1000.0,
                            "workerQueueMs": startup_worker.duration_since(startup_permitted).as_secs_f64() * 1000.0,
                            "serveMs": startup_worker.elapsed().as_secs_f64() * 1000.0,
                            "status": response.status().as_u16(), "bytes": response.body().len(),
                        }));
                    }
                    if let Some(timing) = timing {
                        timing.finish(response.status().as_u16(), response.body().len());
                    }
                    responder.respond(response);
                });
            });
        })
        .invoke_handler(perf_log::startup_handler(tauri::generate_handler![
            commands::somi::somi_status,
            commands::somi::somi_sync_now,
            commands::somi::somi_open_login,
            commands::somi::somi_logout,
            commands::somi::somi_search,
            commands::somi::somi_fill_covers,
            commands::somi::somi_open_post,
            commands::somi::somi_save_page,
            commands::somi::somi_toggle_bookmark,
            commands::somi::somi_sync_state,
            auto_jobs::auto_jobs_status,
            auto_jobs::run_auto_job,
            auto_jobs::stop_auto_job,
            manga_scans::manga_spine_scan_progress,
            activities::activity_snapshot,
            brave_link::open_in_brave,
            link_preview::home_link_preview,
            link_preview::home_link_thumbnail,
            link_preview::home_link_import,
            activities::dismiss_activity,
            workload::workload_launch_settled,
            extension_api::report_picker_privacy,
            perf_log::perf_log_enabled,
            perf_log::perf_log_append,
            media_protocol_queue::media_view_changed,
            workload::workload_profile,
            performance::performance_profile,
            motion::motion_preference,
            workload::workload_quit,
            workload::workload_close_window,
            exchange::exchange_snapshot,
            exchange::exchange_send,
            exchange::exchange_cancel,
            exchange::exchange_retry,
            exchange::exchange_mark_seen,
            exchange::exchange_refresh,
            exchange::exchange_direct_receive_status,
            exchange::exchange_open_firewall,
            exchange::exchange_open,
            exchange::exchange_reveal,
            exchange::exchange_open_folder,
            exchange::exchange_set_token,
            exchange::exchange_thumbnail,
            commands::home::get_home_overview,
            commands::folder_pins::folder_pins,
            commands::folder_pins::change_folder_pins,
            commands::favorite_characters::favorite_characters,
            commands::favorite_characters::change_favorite_characters,
            commands::clipboard_image::stage_clipboard_image,
            commands::clipboard_image::remove_clipboard_image,
            commands::cards::card_state,
            commands::cards::card_open_pack,
            commands::cards::card_keep_pack,
            commands::cards::card_pack,
            commands::cards::card_album,
            commands::cards::card_set_trashed,
            commands::cards::card_art_url,
            commands::home_media::get_home_media,
            commands::home::set_av_favorite,
            commands::home::list_av_favorites,
            commands::release_calendar::get_release_calendar,
            commands::release_calendar::refresh_server_calendar_cache,
            commands::release_calendar::server_release_calendar_enabled,
            commands::release_calendar::server_release_wishlist_owned,
            commands::release_calendar::get_server_release_calendar_status,
            commands::release_calendar::request_server_release_calendar,
            commands::release_calendar::refresh_release_calendar,
            commands::release_calendar::refresh_release_calendar_now,
            commands::release_calendar::list_release_wishlist,
            commands::release_calendar::add_release_wishlist_item,
            commands::release_calendar::remove_release_wishlist_item,
            commands::release_calendar::set_release_wishlist_muted,
            commands::release_calendar::acknowledge_release_wishlist_events,
            commands::release_calendar::run_due_release_wishlist,
            commands::auto_tags::get_asset_auto_tags,
            commands::auto_tags::list_auto_tag_vocabulary,
            commands::auto_tags::edit_asset_auto_tag,
            commands::auto_tags::get_auto_tag_import_summary,
            commands::auto_tags::import_auto_tags,
            commands::auto_tags::get_auto_tag_inbox,
            commands::auto_tags::set_auto_tag_inbox,
            commands::auto_tags::run_auto_tag_inbox_now,
            commands::tagger_review::tagger_review_items,
            commands::character_suggestions::character_suggestions,
            commands::character_suggestions::character_suggestion_detail,
            commands::character_suggestions::ignored_character_suggestions,
            commands::character_suggestions::set_character_suggestion_ignored,
            commands::character_suggestions::register_character_suggestion,
            commands::character_suggestions::merge_character_suggestion,
            commands::tagger_review::preview_tagger_review,
            commands::tagger_review::apply_tagger_review,
            commands::artists::list_artist_style_suggestions,
            commands::artists::artist_style_suggestion,
            commands::artists::dismiss_artist_style_suggestion,
            commands::artists::import_artist_style_features,
            commands::artists::artist_style_status,
            commands::nl_search::description_search_status,
            commands::nl_search::prewarm_description_search,
            commands::nl_search::search_by_description,
            commands::artists::get_artist_overview,
            commands::artists::list_artists,
            commands::artists::get_artist,
            commands::artists::get_artist_today,
            commands::artists::list_artist_merge_suggestions,
            commands::artists::preview_artist_source_fill,
            commands::artists::apply_artist_source_fill,
            commands::artists::get_artist_caption_labels,
            commands::artists::get_asset_artist,
            commands::artists::set_artist_display_name,
            commands::artists::set_artist_flags,
            commands::artists::merge_artists,
            commands::artists::detach_artist_member,
            commands::artists::detach_artist_assignments,
            commands::artists::dismiss_artist_merge_suggestion,
            commands::artists::assign_assets_to_artist,
            commands::artists::set_artist_settings,
            commands::artists::list_artist_excluded_folders,
            commands::artists::set_artist_excluded_folders,
            commands::open_library,
            commands::get_extension_connection,
            commands::get_internal_playback_url,
            commands::get_internal_vault_playback_url,
            commands::inspect_metadata_import,
            commands::ensure_daily_backup,
            commands::list_metadata_backups,
            commands::restore_metadata_backup,
            commands::purge_expired_trash,
            commands::list_classifications,
            commands::create_classification,
            commands::rename_classification,
            commands::update_classification_appearance,
            commands::move_classification,
            commands::delete_classification,
            commands::list_albums,
            commands::create_album,
            commands::ensure_likes_album,
            commands::rename_album,
            commands::move_album,
            commands::update_album_appearance,
            commands::delete_album,
            commands::get_asset_albums,
            commands::patch_asset_albums,
            commands::list_collections,
            commands::search_mangadex,
            commands::preview_mangadex,
            commands::apply_mangadex,
            commands::refresh_mangadex,
            commands::get_mangadex_connection,
            commands::get_igdb_credential_status,
            commands::set_igdb_credentials,
            commands::delete_igdb_credentials,
            commands::search_igdb_games,
            commands::preview_igdb_game,
            commands::apply_igdb_game,
            commands::connect_igdb_game,
            commands::refresh_igdb_game,
            commands::get_igdb_connection,
            commands::replace_igdb_game_artwork,
            commands::get_stashdb_credential_status,
            commands::av::get_av_stashdb_status,
            commands::av::get_av_stashdb_profile_detail,
            commands::av::preview_av_stashdb_image,
            commands::set_stashdb_credentials,
            commands::delete_stashdb_credentials,
            commands::get_tmdb_credential_status,
            commands::set_tmdb_token,
            commands::delete_tmdb_token,
            commands::search_tmdb_movies,
            commands::preview_tmdb_movie,
            commands::apply_tmdb_movie,
            commands::refresh_tmdb_movie,
            commands::get_tmdb_connection,
            commands::replace_tmdb_movie_artwork,
            commands::get_kakao_credential_status,
            commands::set_kakao_api_key,
            commands::delete_kakao_api_key,
            commands::search_kakao,
            commands::apply_kakao,
            commands::refresh_kakao,
            commands::get_book_connection,
            commands::get_release_watch_status,
            commands::set_release_watch_enabled,
            commands::take_unread_release_changes,
            commands::run_due_release_watch,
            commands::run_collection_updates,
            commands::get_collection_update_status,
            commands::server_release_checks_enabled,
            commands::request_server_release_check,
            commands::list_ownership_tracking,
            commands::create_collection,
            commands::update_collection,
            commands::delete_collection,
            commands::set_collection_cover,
            commands::get_asset_collections,
            commands::patch_asset_collections,
            commands::set_collection_showcase,
            commands::set_collection_volume_range,
            commands::list_kakao_reviews,
            commands::set_kakao_partial_dismissed,
            commands::get_asset_classifications,
            commands::list_assets,
            commands::refresh_assets,
            commands::list_source_group_assets,
            commands::list_asset_creators,
            commands::get_revisit_slate,
            commands::prepare_revisit_color_bundle,
            commands::reshuffle_revisit_bundle,
            commands::reshuffle_revisit_slate,
            commands::record_asset_opened,
            commands::record_assets_exposed,
            commands::set_revisit_preference,
            commands::list_asset_date_buckets,
            commands::index_missing_similarity_hashes,
            commands::get_image_similarity_scan,
            commands::start_image_similarity_scan,
            commands::run_image_similarity_scan_batch,
            commands::list_similarity_reviews,
            commands::decide_similarity_review,
            commands::similarity_review_inbound_status,
            commands::video_similarity::start_video_similarity_scan,
            commands::video_similarity::get_video_similarity_scan,
            commands::video_similarity::latest_video_similarity_scan,
            commands::video_similarity::cancel_video_similarity_scan,
            commands::video_similarity::resume_video_similarity_scan,
            commands::video_similarity::list_video_similarity_reviews,
            commands::video_similarity::decide_video_similarity_review,
            commands::get_asset,
            commands::update_asset_metadata,
            commands::asset_image_text,
            commands::refresh_asset_image_text,
            commands::trash_assets,
            commands::restore_asset,
            commands::restore_assets,
            commands::list_trash,
            commands::empty_trash,
            commands::get_trash_policy,
            commands::set_trash_policy,
            commands::set_asset_classification,
            commands::characters::list_character_targets,
            commands::characters::character_tagger_tags,
            commands::characters::unlink_character_tagger_tag,
            commands::characters::relink_character_tagger_tag,
            commands::characters::reorder_character_folders,
            commands::characters::character_series,
            commands::characters::save_character_series,
            commands::characters::set_character_container,
            commands::characters::container_conversion_preview,
            commands::characters::convert_to_container,
            commands::characters::character_registration_preview,
            commands::characters::browse_character_assets,
            commands::characters::save_character_target,
            commands::characters::save_character_settings,
            commands::characters::replace_character_references,
            commands::characters::inspect_character_reference_regions,
            commands::characters::reference_candidates,
            commands::characters::character_reference_reinforcement,
            commands::characters::undo_reference_reinforcement,
            commands::characters::acknowledge_reference_reinforcement,
            commands::characters::confirm_reference_batch,
            commands::characters::request_character_reference_refresh,
            commands::characters::add_character_learned_references,
            commands::characters::exclude_character_reference,
            commands::characters::create_manual_character,
            commands::characters::complete_character_review,
            commands::characters::set_character_series_asset_excluded,
            commands::characters::character_folder_exclusions,
            commands::characters::character_series_folders,
            commands::characters::character_series_excluded_assets,
            commands::characters::character_groups,
            commands::characters::all_character_groups,
            commands::characters::character_extras,
            commands::characters::ensure_character_extras,
            commands::characters::create_character_extras_group,
            commands::characters::character_folder_group_preview,
            commands::characters::tidy_character_folder_into_group,
            commands::characters::character_extras_suggestions,
            commands::characters::promote_character_extras,
            commands::characters::character_series_unregister_preview,
            commands::characters::unregister_character_series,
            commands::characters::character_subfolder_cleanup_plan,
            commands::characters::apply_character_subfolder_cleanup,
            commands::characters::character_sidebar_counts,
            commands::characters::save_character_group,
            commands::characters::reorder_character_groups,
            commands::characters::character_conversion_preview,
            commands::characters::character_series_move_preview,
            commands::characters::move_character_to_series,
            commands::characters::convert_character_to_folder,
            commands::characters::record_character_decisions,
            commands::characters::move_assets_to_character,
            commands::characters::move_assets_to_characters,
            commands::characters::character_assign_suggestions,
            commands::characters::record_character_decision_batch,
            commands::characters::register_character_folder,
            commands::characters::character_folder_asset_snapshot,
            commands::characters::list_character_decisions,
            commands::characters::start_character_scan,
            commands::characters::retry_failed_character_assets,
            commands::characters::failed_character_asset_count,
            commands::characters::character_incremental_status,
            commands::characters::pause_character_automation,
            commands::characters::set_character_broad_folder_scope,
            commands::characters::pause_character_reference_refresh,
            commands::characters::cancel_character_scan,
            commands::characters::character_scan_runs,
            commands::characters::character_review_page,
            commands::characters::character_review_pending,
            commands::characters::character_shadow_review_page,
            commands::characters::character_shadow_review_summary,
            commands::characters::character_confirm_counts,
            commands::characters::claude_credential_status,
            commands::characters::set_claude_credential,
            commands::characters::delete_claude_credential,
            commands::characters::claude_settings,
            commands::characters::set_claude_settings,
            commands::characters::claude_status,
            commands::characters::claude_member_status,
            commands::characters::claude_member_plan,
            commands::characters::claude_member_control,
            commands::characters::claude_member_excluded_folders,
            commands::characters::claude_member_set_excluded_folders,
            commands::characters::claude_member_recommendations,
            commands::characters::character_shadow_backfill_start,
            commands::characters::character_shadow_backfill_status,
            commands::characters::character_shadow_backfill_cancel,
            commands::characters::character_runtime_status,
            commands::characters::setup_character_runtime,
            commands::characters::set_character_shadow_enabled,
            commands::characters::character_s36_publication,
            commands::characters::clear_character_s36_automatic,
            commands::characters::character_s36_readiness,
            commands::characters::character_review_inbound_status,
            commands::av_link::list_av_link_inbox,
            commands::av_link::get_av_link_candidate,
            commands::av_link::get_av_link_jacket,
            commands::av_link::retry_av_link,
            commands::av_link::fix_av_link_code,
            commands::av_link::dismiss_av_link,
            commands::av_link::apply_av_link,
            commands::av_link::av_link_pending_count,
            commands::av::get_av_details,
            commands::av::get_av_related,
            commands::av::list_av_performer_credits,
            commands::av::get_av_performer,
            commands::av::get_av_performer_profile,
            commands::av::refresh_av_performer_profile,
            commands::av::choose_av_performer_profile,
            commands::av::search_av_performer_profile,
            commands::av::dismiss_av_performer_profile,
            commands::av::clear_av_performer_profile,
            commands::av::preview_av_stashdb_portrait,
            commands::av::use_av_stashdb_portrait,
            commands::av::save_av_person_memo,
            commands::av::merge_av_people,
            commands::av::discard_av_people_merge,
            commands::av::get_av_person_profile_state,
            commands::av::set_av_person_profile_fields,
            commands::av::resolve_av_person_profile_conflict,
            commands::av::list_av_portrait_sources,
            commands::av::set_av_portrait_crop,
            commands::av::preview_av_commons_portrait,
            commands::av::use_av_commons_portrait,
            commands::av::clear_av_portrait,
            commands::av::save_av_details,
            commands::av::search_av_people,
            commands::av::preview_av_artwork,
            commands::av::apply_av_artwork,
            commands::av::get_av_cover_set,
            commands::av::list_av_cover_sets,
            commands::ingest_media,
            commands::prepare_pending_videos,
            commands::retry_video_preparation,
            commands::start_asset_drag,
            commands::get_manga_root,
            commands::set_manga_root,
            commands::get_other_machine_manga_root,
            commands::scan_manga,
            commands::import_local_manga,
            commands::undo_local_manga_import,
            commands::dismiss_local_manga_import,
            commands::refresh_local_manga_thumbnails,
            commands::list_manga_series,
            commands::get_manga_frequent_index,
            commands::list_manga_index_pins,
            commands::add_manga_index_pin,
            commands::remove_manga_index_pin,
            commands::get_manga_local_index,
            commands::purge_vanished_manga_folders,
            commands::preview_manga_catalog_recovery,
            commands::refresh_manga_catalog_recovery_remote,
            commands::apply_manga_catalog_recovery,
            commands::apply_manga_catalog_recovery_selection,
            commands::import_vck_catalog,
            commands::get_online_catalog_status,
            commands::get_catalog_visibility_policy,
            commands::set_catalog_category_hidden,
            commands::set_catalog_tag_blocked,
            commands::search_online_catalog,
            commands::search_catalog_groups,
            commands::cancel_catalog_search,
            commands::get_catalog_group_editions,
            commands::set_catalog_group_representative,
            commands::list_catalog_review,
            commands::generate_catalog_review,
            commands::decide_catalog_review,
            commands::suggest_online_catalog,
            commands::get_online_catalog_work_detail,
            commands::set_online_catalog_bookmark,
            commands::update_online_catalog,
            commands::reset_japanese_catalog_checkpoint,
            commands::run_due_online_catalog_update,
            commands::get_cloud_capture_settings,
            commands::get_cloud_sync_hold,
            commands::set_cloud_sync_hold,
            commands::set_cloud_capture_settings,
            commands::set_cloud_api_token,
            commands::set_cloud_publisher_token,
            commands::delete_cloud_publisher_token,
            commands::cloud_publisher_token_status,
            commands::delete_cloud_api_token,
            commands::test_cloud_capture_connection,
            commands::create_extension_pairing,
            commands::push_cloud_metadata_backup,
            commands::verify_collection_authority_baseline,
            commands::list_collection_trash,
            commands::get_collection_trash_cover,
            commands::restore_collection_work,
            commands::open_collection_authority_report,
            commands::push_cloud_catalog,
            commands::reconcile_catalog_bookmarks,
            commands::flush_catalog_bookmark_outbox,
            commands::sync_asset_authority,
            commands::reconcile_album_authority,
            commands::reconcile_classification_authority,
            commands::flush_classification_outbox,
            commands::classification_sync_status,
            commands::flush_album_outbox,
            commands::album_sync_status,
            commands::authority_sync_health,
            commands::acknowledge_authority_drops,
            commands::push_cloud_characters,
            commands::run_due_mobile_publications,
            commands::restore_cloud_metadata_backup,
            commands::run_due_cloud_capture_sync,
            commands::cloud_backfill_preflight,
            commands::cloud_backfill_seed,
            commands::cloud_backfill_run_cycle,
            commands::cloud_backfill_progress,
            commands::cloud_backfill_retry_failed,
            commands::cloud_backfill_set_control_state,
            commands::cloud_backfill_reconcile,
            commands::set_online_catalog_update_settings,
            commands::resolve_online_catalog_work,
            commands::list_unread_release_changes,
            commands::list_volume_ownership,
            commands::get_library_statistics,
            commands::notes_request,
            commands::measure_library_derivative_storage,
            commands::record_collection_opened,
            commands::set_owned_volume_count,
            commands::set_volume_ownership,
            commands::list_release_inbox,
            commands::list_release_board,
            commands::acknowledge_release_events,
            commands::get_remote_reading_progress,
            commands::save_remote_reading_progress,
            commands::clear_remote_manga_cache,
            commands::inspect_book_import,
            commands::import_book_collections,
            commands::inspect_legacy_package_migration,
            commands::execute_legacy_package_migration,
            commands::encrypted_vault_status,
            commands::create_encrypted_vault,
            commands::unlock_encrypted_vault,
            commands::lock_encrypted_vault,
            commands::forget_encrypted_vault_key,
            commands::change_encrypted_vault_password,
            commands::import_into_encrypted_vault,
            commands::encrypted_vault_import_status,
            commands::list_encrypted_vault_items,
            commands::set_encrypted_vault_title,
            commands::list_encrypted_vault_folders,
            commands::set_video_thumbnail_from_frame,
            commands::set_encrypted_vault_thumbnail_from_frame,
            commands::set_encrypted_vault_thumbnail_image,
            commands::record_encrypted_vault_video_durations,
            commands::fill_encrypted_vault_video_durations,
            commands::create_encrypted_vault_folder,
            commands::rename_encrypted_vault_folder,
            commands::move_encrypted_vault_folder,
            commands::delete_encrypted_vault_folder,
            commands::move_encrypted_vault_items_to_folder,
            commands::preview_encrypted_vault_sidecar_cleanup,
            commands::apply_encrypted_vault_sidecar_cleanup,
            commands::import_files_into_encrypted_vault,
            commands::trash_encrypted_vault_items,
            commands::restore_encrypted_vault_items,
            commands::delete_encrypted_vault_items,
            commands::empty_encrypted_vault_trash,
            commands::export_encrypted_vault_items,
            commands::encrypted_vault_export_status,
            commands::get_collection_source_root,
            commands::set_collection_source_root,
            commands::list_collection_covers,
            commands::import_collection_artworks,
            commands::launchbox::fetch_launchbox_spine,
            commands::launchbox::fetch_launchbox_spines,
            commands::list_collection_work_artworks,
            commands::list_collection_volumes,
            commands::get_collection_work_record,
            commands::list_collection_shelf_cases,
            commands::save_collection_work_record,
            commands::list_collection_cover_focus,
            commands::start_collection_cover_focus,
            commands::sync_mangadex_volume_covers,
            commands::archive::archive_list_roots,
            commands::archive::archive_add_root,
            commands::archive::archive_rename_root,
            commands::archive::archive_remove_root,
            commands::archive::archive_scan_root,
            commands::archive::archive_list_root_folders,
            commands::archive::archive_list_tags,
            commands::archive::archive_query_listing,
            commands::archive::archive_probe_video_items,
            commands::archive::archive_set_items_favorite,
            commands::archive::archive_set_folder_favorite,
            commands::archive::archive_update_item_playback,
            commands::archive::archive_set_items_tags,
            commands::archive::archive_set_folder_tags,
            commands::archive::archive_trash_entries,
            commands::archive::archive_import_to_library,
            commands::archive::archive_open_external,
            commands::archive::archive_reveal_item,
            commands::archive::archive_reveal_folder,
        ]))
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                manga_scans::stop();
                library::Library::finalize_pending_local_manga_imports();
                app.state::<library::nl_search_worker::Manager>().shutdown();
            }
        });
}
