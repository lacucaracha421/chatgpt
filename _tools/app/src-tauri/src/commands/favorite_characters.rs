//! PC bridge for the favourite characters: the cloud credential stays native.
use super::{background_task_error, current_required, AppState, CommandError};
use crate::cloud::client::favorite_characters::{FavoriteCharacters, FavoriteCommand};
use crate::library::{credential, error::LibraryError, Library};
use tauri::State;

pub(crate) fn client(
    library: &Library,
) -> Result<
    (
        crate::cloud::client::CloudClient,
        credential::CloudCredential,
    ),
    LibraryError,
> {
    let config = library.cloud_sync_config()?;
    if !config.enabled {
        return Err(LibraryError::InvalidCloudSyncConfig);
    }
    let endpoint = config
        .api_base_url
        .ok_or(LibraryError::InvalidCloudSyncConfig)?;
    Ok((
        library.cloud_client(&endpoint)?,
        credential::read_cloud_api_token_os()?,
    ))
}

#[tauri::command]
pub async fn favorite_characters(
    state: State<'_, AppState>,
) -> Result<FavoriteCharacters, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let (client, token) = client(&library)?;
        let document = client.favorite_characters(token.expose())?;
        Ok::<_, LibraryError>(document)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn change_favorite_characters(
    commands: Vec<FavoriteCommand>,
    state: State<'_, AppState>,
) -> Result<FavoriteCharacters, CommandError> {
    let library = current_required(state)?;
    let linking = commands
        .iter()
        .any(|command| matches!(command, FavoriteCommand::Link { .. }));
    tauri::async_runtime::spawn_blocking(move || {
        let (client, token) = client(&library)?;
        let document = client.change_favorite_characters(&commands, token.expose())?;
        Ok::<_, LibraryError>(document)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(|error| {
        if linking && matches!(error, LibraryError::CloudObjectKeyConflict) {
            CommandError {
                code: "favoriteCharacterExists",
                message: "이미 추가된 캐릭터입니다. 다른 캐릭터를 선택하세요.".into(),
            }
        } else {
            CommandError::from(error)
        }
    })
}
