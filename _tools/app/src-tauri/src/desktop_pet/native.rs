//! Desktop pet data shared with the native window. Pet archives and the
//! machine settings file retain their existing format and validation rules.
pub use super::{Playback, Settings, BUILTIN};
use super::{machine_settings, pet_archive, Patch, CHANGES};
pub use pet_archive::PetInfo;
use std::path::{Path, PathBuf};

pub enum Change {
    Read,
    Toggle,
    Follow,
    Size(u32),
    Select(String),
    Motion(u8, Playback),
    Import(PathBuf),
}
pub struct View {
    pub settings: Settings,
    pub pets: Vec<PetInfo>,
    pub pixels: Option<image::RgbaImage>,
    pub fallback: bool,
}

pub fn enabled(path: &Path) -> bool {
    machine_settings::desktop_pet(path).is_ok_and(|s| s.enabled)
}
pub fn fullscreen() -> bool {
    use windows_sys::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    let mut state = 0;
    // SAFETY: the shell writes one QUERY_USER_NOTIFICATION_STATE into our local value.
    let result = unsafe { SHQueryUserNotificationState(&mut state) };
    result == 0
        && matches!(
            state,
            QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
        )
}

pub fn update(path: &Path, loaded: &str, change: Change) -> Result<View, &'static str> {
    let _guard = CHANGES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = path
        .parent()
        .ok_or("PC 설정 경로 확인 필요")?
        .join("desktop-pets");
    let mut settings = machine_settings::desktop_pet(path).map_err(|_| "펫 설정 읽기 실패")?;
    let mut patch = Patch::default();
    let save = !matches!(change, Change::Read);
    match change {
        Change::Read => {}
        Change::Toggle => patch.enabled = Some(!settings.enabled),
        Change::Follow => patch.follow_lakomics = Some(!settings.follow_lakomics),
        Change::Size(width) => patch.size = Some(width),
        Change::Select(id) => patch.pet_id = Some(id),
        Change::Motion(row, mode) => {
            if row >= 9 || !(50..=200).contains(&mode.speed) {
                return Err("동작 설정 확인 필요");
            }
            patch.motions = Some([(row, mode)].into());
        }
        Change::Import(path) => {
            let info = pet_archive::import(&dir, &path)
                .map_err(|_| "펫 가져오기 실패 · ZIP의 pet.json과 투명 PNG·WebP 규격 확인 필요")?;
            patch.pet_id = Some(info.id);
        }
    }
    let pets = pet_archive::list(&dir).map_err(|_| "저장된 펫 목록 확인 실패")?;
    let selecting = patch.pet_id.is_some();
    settings.apply(patch);
    let requested = settings.pet_id.clone();
    settings.normalize_with(|id| pets.iter().any(|p| p.id == id));
    let mut pixels = None;
    if settings.pet_id != BUILTIN && loaded != settings.pet_id {
        pixels = pet_archive::pc_sheet(&dir, &settings.pet_id);
        if pixels.is_none() {
            settings.pet_id = BUILTIN.to_owned();
        }
    }
    let fallback = settings.pet_id != requested;
    if fallback && selecting {
        return Err("펫 이미지 읽기 실패 · ZIP 다시 가져오기 필요");
    }
    if save {
        machine_settings::set_desktop_pet(path, &settings).map_err(|_| "펫 설정 저장 실패")?;
    }
    Ok(View {
        settings,
        pets,
        pixels,
        fallback,
    })
}
