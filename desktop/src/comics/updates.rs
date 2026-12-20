//! Native catalog scheduling is independent of the currently displayed language.
use crate::{asset_actions::Library, Comics, Trial};
use slint::{ComponentHandle, Timer, TimerMode};
use std::{rc::Rc, time::Duration};

pub(crate) fn attach(app: &Trial, library: Rc<Library>) {
    super::local::attach(app, library.clone());
    super::orphans::attach(app, library.clone());
    super::imports::attach(app, library.clone());
    super::preferences::attach(app, library.clone());
    super::maintenance::attach(app, library.clone());
    super::review::attach(app, library.clone());
    super::recovery::attach(app, library.clone());
    attach_schedule(app, library.clone());
    super::visibility::attach(app, library.clone());
    let tick = Timer::default();
    let weak = app.as_weak();
    let check = move || {
        if let Some(app) = weak.upgrade() {
            app.global::<Comics>().invoke_update_catalog(false);
        }
    };
    Timer::single_shot(Duration::from_secs(5), check.clone());
    tick.start(TimerMode::Repeated, Duration::from_secs(60), check);
    let weak = app.as_weak();
    let hide = Rc::new(Timer::default());
    app.global::<Comics>().on_update_catalog(move |manual| {
        // The callback owns the timer for this window's lifetime.
        let _keep_alive = &tick;
        let Some(app) = weak.upgrade() else { return };
        let ui = app.global::<Comics>();
        if !ui.get_editable()
            || ui.get_update_busy()
            || ui.get_tools_busy()
            || ui.get_review_busy()
            || ui.get_local_busy()
            || ui.get_schedule_busy()
            || app.get_private_mode()
            || app.get_catalog_error()
            || manual && (!app.get_comics_open() || !ui.get_catalog())
        {
            return;
        }
        let hide = hide.clone();
        ui.set_update_busy(true);
        if manual {
            ui.set_show_result(false);
        }
        library.catalog_write(
            &app,
            move |editor| editor.inner.pc_refresh_catalogs(manual),
            move |app, result| {
                let ui = app.global::<Comics>();
                ui.set_update_busy(false);
                let note = match result {
                    Ok(None) => return,
                    Ok(Some(message)) => {
                        ui.set_catalog_revision(ui.get_catalog_revision().wrapping_add(1));
                        reload_grid(&app);
                        message
                    }
                    Err(error) => error.to_string(),
                };
                ui.set_update_result(note.into());
                if app.get_comics_open() && ui.get_catalog() && !app.get_private_mode() {
                    ui.set_show_result(true);
                    let weak = app.as_weak();
                    hide.start(TimerMode::SingleShot, Duration::from_secs(8), move || {
                        if let Some(app) = weak.upgrade() {
                            app.global::<Comics>().set_show_result(false);
                        }
                    });
                }
            },
        );
    });
}

fn attach_schedule(app: &Trial, library: Rc<Library>) {
    let weak = app.as_weak();
    app.global::<Comics>().on_schedule(move |enabled, seconds| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        if !ui.get_editable()
            || !app.get_settings_open()
            || app.get_private_mode()
            || app.get_catalog_error()
            || ui.get_schedule_busy()
        {
            return;
        }
        // Zero refreshes the display without changing the shared schedule.
        let change = match seconds {
            0 => None,
            3600 | 21600 | 86400 => Some((enabled, seconds as u64)),
            value if value == ui.get_schedule_seconds() && value >= 60 => {
                Some((enabled, value as u64))
            }
            _ => return,
        };
        ui.set_schedule_busy(true);
        ui.set_schedule_error(Default::default());
        library.catalog_write(
            &app,
            move |editor| {
                editor
                    .inner
                    .pc_catalog_schedule(change)
                    .map(|(enabled, seconds)| {
                        (enabled, seconds, editor.inner.pc_catalog_installed())
                    })
            },
            |app, result| {
                let ui = app.global::<Comics>();
                ui.set_schedule_busy(false);
                match result {
                    Ok((enabled, seconds, installed)) => {
                        ui.set_catalog_missing(!installed);
                        ui.set_schedule_enabled(enabled);
                        ui.set_schedule_seconds(seconds.try_into().unwrap_or_default());
                    }
                    Err(message) => ui.set_schedule_error(message.into()),
                }
            },
        );
    });
}

pub(super) fn reload_grid(app: &Trial) {
    let ui = app.global::<Comics>();
    if !app.get_comics_open() || app.get_private_mode() || !ui.get_catalog() {
        return;
    }
    if ui.get_selected() >= 0 || ui.get_page() >= 0 {
        // The detail/reader Back action already refreshes a dirty grid.
        ui.set_dirty(true);
    } else if ui.get_loading() || ui.get_saving() {
        let weak = app.as_weak();
        Timer::single_shot(Duration::from_millis(250), move || {
            if let Some(app) = weak.upgrade() {
                reload_grid(&app);
            }
        });
    } else {
        // Positive requests reuse the submitted query, page and scroll offset.
        ui.invoke_load(ui.get_list_page().max(1));
    }
}
