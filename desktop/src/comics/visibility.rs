//! Persist explicit visibility changes only. "Include hidden" lives in the active query.
use crate::{asset_actions::Library, ComicLink, Comics, Trial};
use app_lib::library::{models::CatalogBlockedTag, native_manga::VisibilityChange};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    let ui = app.global::<Comics>();
    let labels = super::detail::CATEGORIES[1..]
        .iter()
        .map(|label| slint::SharedString::from(*label))
        .collect::<Vec<_>>();
    ui.set_category_labels(ModelRc::new(VecModel::from(labels)));
    ui.on_blocked(|tags, filter| tags.iter().any(|tag| tag.filter == filter));
    let (weak, db) = (app.as_weak(), library.clone());
    ui.on_read_policy(move || request(&weak.unwrap(), &db, None));
    let (weak, db) = (app.as_weak(), library.clone());
    ui.on_hide_category(move |id, hidden| {
        request(
            &weak.unwrap(),
            &db,
            Some(VisibilityChange::Category(id as i64, hidden)),
        );
    });
    let weak = app.as_weak();
    ui.on_block_tag(move |namespace, value, blocked| {
        let app = weak.unwrap();
        if namespace.trim().is_empty() || value.trim().is_empty() {
            return;
        }
        let tag = CatalogBlockedTag {
            namespace: namespace.trim().into(),
            value: value.trim().into(),
        };
        request(&app, &library, Some(VisibilityChange::Tag(tag, blocked)));
    });
}

fn request(app: &Trial, library: &Library, change: Option<VisibilityChange>) {
    let ui = app.global::<Comics>();
    let writing = change.is_some();
    if !ui.get_editable()
        || ui.get_policy_busy()
        || app.get_private_mode()
        || app.get_catalog_error()
        || (!app.get_settings_open() && !app.get_comics_open())
        || (writing && !ui.get_policy_ready())
    {
        return;
    }
    ui.set_policy_busy(true);
    ui.set_policy_error(Default::default());
    library.catalog_write(
        app,
        move |editor| {
            editor
                .inner
                .pc_catalog_visibility(change)
                .map(|policy| (policy, editor.inner.pc_catalog_installed()))
        },
        move |app, result| {
            let ui = app.global::<Comics>();
            ui.set_policy_busy(false);
            if app.get_private_mode() || (!app.get_comics_open() && !app.get_settings_open()) {
                return;
            }
            match result {
                Ok((policy, installed)) => {
                    ui.set_catalog_missing(!installed);
                    let hidden = (1..super::detail::CATEGORIES.len() as i64)
                        .map(|category| policy.hidden_categories.contains(&category))
                        .collect::<Vec<_>>();
                    let tags = policy
                        .blocked_tags
                        .into_iter()
                        .map(|t| ComicLink {
                            filter: super::comics::tag(&t.namespace, &t.value).into(),
                            label: format!("{} · {}", t.namespace, t.value).into(),
                            namespace: t.namespace.into(),
                            raw: t.value.into(),
                            ..Default::default()
                        })
                        .collect::<Vec<_>>();
                    ui.set_hidden_categories(ModelRc::new(VecModel::from(hidden)));
                    ui.set_blocked_tags(ModelRc::new(VecModel::from(tags)));
                    ui.set_policy_ready(true);
                    if writing {
                        ui.set_catalog_revision(ui.get_catalog_revision().wrapping_add(1));
                        ui.invoke_reload_index();
                        super::updates::reload_grid(&app);
                    }
                }
                Err(msg) => {
                    ui.set_policy_error(msg.into());
                    if !app.get_settings_open() {
                        ui.set_notice(msg.into());
                    }
                }
            }
        },
    );
}
