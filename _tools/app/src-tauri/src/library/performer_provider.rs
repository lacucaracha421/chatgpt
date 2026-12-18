//! Shared provider routing for desktop commands and the native performer view.
use crate::library::{
    av_models::*,
    av_portrait::AvPortraitState,
    av_stashdb::{AvPerformerProfile, AvProfileState},
    Library,
};

pub(crate) fn refresh_av_performer_profile(
    library: &Library,
    person_id: &str,
    force: bool,
    profiles: &AvProfileState,
) -> Result<Option<AvPerformerProfile>, AvError> {
    if library.stashdb_routed()? {
        return library.refresh_av_performer_profile_relay_with(
            person_id,
            force,
            profiles,
            &library.stashdb_relay()?,
        );
    }
    let key = crate::library::credential::read_stashdb_key_os()?;
    let http = crate::library::av_link::provider::NetworkClient::new();
    library.refresh_av_performer_profile_with(
        person_id,
        force,
        profiles,
        &http,
        key.as_ref().map(|k| k.api_key.as_str()),
    )
}

pub(crate) fn choose_av_performer_profile(
    library: &Library,
    person_id: &str,
    stashdb_id: &str,
    profiles: &AvProfileState,
) -> Result<AvPerformerProfile, AvError> {
    if library.stashdb_routed()? {
        return library.queue_av_performer_profile_relay_with(
            person_id,
            Some(stashdb_id),
            profiles,
            &library.stashdb_relay()?,
        );
    }
    let key = crate::library::credential::read_stashdb_key_os()?;
    let http = crate::library::av_link::provider::NetworkClient::new();
    library.choose_av_performer_profile_with(
        person_id,
        stashdb_id,
        profiles,
        &http,
        key.as_ref().map(|k| k.api_key.as_str()),
    )
}

pub(crate) fn search_av_performer_profile(
    library: &Library,
    person_id: &str,
) -> Result<AvPerformerProfile, AvError> {
    if library.stashdb_routed()? {
        return library
            .search_av_performer_profile_relay_with(person_id, &library.stashdb_relay()?);
    }
    let key = crate::library::credential::read_stashdb_key_os()?;
    let http = crate::library::av_link::provider::NetworkClient::new();
    library.search_av_performer_profile_with(
        person_id,
        &http,
        key.as_ref().map(|k| k.api_key.as_str()),
    )
}

pub(crate) fn dismiss_av_performer_profile(
    library: &Library,
    person_id: &str,
    profiles: &AvProfileState,
) -> Result<AvPerformerProfile, AvError> {
    if library.stashdb_routed()? {
        return library.dismiss_av_performer_profile_routed(person_id, profiles);
    }
    library.dismiss_av_performer_profile(person_id, profiles)
}

pub(crate) fn clear_av_performer_profile(
    library: &Library,
    person_id: &str,
    profiles: &AvProfileState,
) -> Result<(), AvError> {
    if library.stashdb_routed()? {
        library.queue_av_performer_profile_relay_with(
            person_id,
            None,
            profiles,
            &library.stashdb_relay()?,
        )?;
        return Ok(());
    }
    library.clear_av_performer_profile(person_id, profiles)
}

pub(crate) fn preview_av_stashdb_portrait(
    library: &Library,
    person_id: &str,
    image_id: &str,
    portraits: &AvPortraitState,
) -> Result<AvStashdbPreview, AvError> {
    if library.stashdb_routed()? {
        return library.preview_av_stashdb_portrait_relay_with(
            person_id,
            image_id,
            portraits,
            &library.stashdb_relay()?,
        );
    }
    if crate::library::credential::read_stashdb_key_os()?.is_none() {
        return Err(AvError::Invalid);
    }
    library.preview_av_stashdb_portrait_with(
        person_id,
        image_id,
        portraits,
        &crate::library::av_link::provider::NetworkClient::new(),
    )
}

pub(crate) fn use_av_stashdb_portrait(
    library: &Library,
    person_id: &str,
    portraits: &AvPortraitState,
) -> Result<AvPortrait, AvError> {
    if library.stashdb_routed()? {
        return library.use_av_stashdb_portrait_relay_with(
            person_id,
            portraits,
            &library.stashdb_relay()?,
        );
    }
    library.use_av_stashdb_portrait(person_id, portraits)
}

pub(crate) fn get_av_stashdb_profile_detail(
    library: &Library,
    person_id: &str,
) -> Result<Option<AvPerformerProfile>, AvError> {
    if library.stashdb_routed()? {
        return library.stashdb_profile_detail_with(person_id, &library.stashdb_relay()?);
    }
    library.get_av_performer_profile(person_id)
}
