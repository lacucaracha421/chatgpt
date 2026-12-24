//! Codex pet packs stay in this desktop's settings, independent of the active library.
use image::{GenericImageView, ImageFormat, ImageReader};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{BufReader, Cursor, Read, Write},
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager};
use zip::ZipArchive;

const MAX_SHEET: u64 = 20 * 1024 * 1024;
const MAX_MANIFEST: u64 = 64 * 1024;
const MAX_ZIP: u64 = 32 * 1024 * 1024;
const KIM_PINE: &str = "d1ff1baa81cb755611cd33d619421e3e41cc82c98e662fbadf6436f46beb0454";
const KIM_PINE_LEGACY: &str = "2732b0c7b0b16d66f4c387db4bbefd6075b3df84ed0b77975987acd070757d27";
const BAD_ZIP: &str = "펫 ZIP 파일을 읽을 수 없어요.";
const BAD_SHEET: &str = "투명 PNG 또는 WebP 펫 이미지가 필요해요.";
const SAVE_ERROR: &str = "PC에 펫을 저장하지 못했어요.";
const LOAD_ERROR: &str = "저장한 펫을 불러오지 못했어요.";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    display_name: String,
    #[serde(default)]
    description: String,
    spritesheet_path: String,
}

#[derive(Serialize, Deserialize)]
pub struct PetInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub rows: u32,
}

fn directory(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_config_dir()
        .map_err(|_| LOAD_ERROR)?
        .join("desktop-pets"))
}

fn valid_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|ch| ch.is_ascii_hexdigit())
}

pub(crate) fn exists(app: &AppHandle, id: &str) -> bool {
    valid_id(id)
        && directory(app)
            .is_ok_and(|dir| dir.join(format!("{id}.json")).is_file() && dir.join(id).is_file())
}

fn bounded(reader: impl Read, limit: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

// Manifest paths are archive lookups only. Neither the filename nor the supplied pet id
// ever becomes part of a filesystem path.
fn entry(zip: &mut ZipArchive<BufReader<File>>, name: &str, limit: u64) -> Result<Vec<u8>, String> {
    let file = zip
        .by_name(name)
        .map_err(|_| "펫 ZIP 안에 필요한 파일이 없어요.")?;
    if !file.is_file() || file.enclosed_name().is_none() || file.size() > limit {
        return Err("펫 ZIP의 경로나 파일 크기를 확인해 주세요.".into());
    }
    bounded(file, limit).map_err(|_| BAD_ZIP.into())
}

fn decode_sheet(sheet: &[u8]) -> Result<(u32, image::RgbaImage), String> {
    let format = image::guess_format(sheet).map_err(|_| BAD_SHEET)?;
    if !matches!(format, ImageFormat::WebP | ImageFormat::Png) {
        return Err(BAD_SHEET.into());
    }
    // Check dimensions before decoding untrusted pixels.
    let rows = match ImageReader::with_format(Cursor::new(sheet), format).into_dimensions() {
        Ok((1536, 1872)) => 9,
        Ok((1536, 2288)) => 11,
        _ => return Err("펫 이미지 크기는 1536×1872 또는 1536×2288이어야 해요.".into()),
    };
    let rgba = image::load_from_memory_with_format(sheet, format)
        .map_err(|_| BAD_SHEET)?
        .into_rgba8();
    let frames = [6, 8, 8, 4, 5, 8, 6, 6, 6, 8, 8];
    for row in 0..rows {
        for col in 0..8 {
            let visible = rgba
                .view(col * 192, row * 208, 192, 208)
                .pixels()
                .any(|(_, _, pixel)| pixel[3] != 0);
            if visible != (col < frames[row as usize]) {
                return Err(format!(
                    "펫 이미지의 {}행 {}열을 확인해 주세요.",
                    row + 1,
                    col + 1
                ));
            }
        }
    }
    Ok((rows, rgba))
}

pub(crate) fn pc_sheet(dir: &Path, id: &str) -> Option<image::RgbaImage> {
    if !valid_id(id) {
        return None;
    }
    let bytes = bounded(File::open(dir.join(id)).ok()?, MAX_SHEET).ok()?;
    let (_, image) = decode_sheet(&bytes).ok()?;
    Some(image)
}

fn save(path: &Path, data: &[u8]) -> Result<(), String> {
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or(SAVE_ERROR)?)
        .map_err(|_| SAVE_ERROR)?;
    temp.write_all(data).map_err(|_| SAVE_ERROR)?;
    temp.persist(path).map_err(|_| SAVE_ERROR)?;
    Ok(())
}

pub(crate) fn import(dir: &Path, path: &Path) -> Result<PetInfo, String> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
        || !path.is_file()
    {
        return Err("펫 ZIP 파일 한 개를 선택해 주세요.".into());
    }
    let file = File::open(path).map_err(|_| BAD_ZIP)?;
    if file.metadata().map_err(|_| BAD_ZIP)?.len() > MAX_ZIP {
        return Err("펫 ZIP 파일은 32MB까지 가져올 수 있어요.".into());
    }
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|_| BAD_ZIP)?;
    let manifest = {
        let mut names = zip
            .file_names()
            .filter(|name| name.rsplit('/').next() == Some("pet.json"));
        let name = names
            .next()
            .ok_or("ZIP 안에 pet.json이 없어요.")?
            .to_owned();
        if names.next().is_some() {
            return Err("펫이 하나만 들어 있는 ZIP 파일을 선택해 주세요.".into());
        }
        name
    };
    let raw = entry(&mut zip, &manifest, MAX_MANIFEST)?;
    let meta: Manifest = serde_json::from_slice(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw))
        .map_err(|_| "펫 정보 파일을 읽을 수 없어요.")?;
    let name = meta.display_name.trim();
    let relative = meta.spritesheet_path.replace('\\', "/");
    if name.is_empty()
        || relative.starts_with('/')
        || relative.contains(':')
        || relative.split('/').any(|part| part == "..")
    {
        return Err("펫 이름과 이미지 경로를 확인해 주세요.".into());
    }
    let base = manifest.trim_end_matches("pet.json");
    let sheet = entry(
        &mut zip,
        &format!("{base}{}", relative.trim_start_matches("./")),
        MAX_SHEET,
    )?;
    let (rows, _) = decode_sheet(&sheet)?;
    let id = Sha256::digest(&sheet)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let mut pet = PetInfo {
        id,
        name: name.to_owned(),
        description: meta.description,
        rows,
    };
    if matches!(pet.id.as_str(), KIM_PINE | KIM_PINE_LEGACY) {
        pet.id = "kim-pine".into();
        return Ok(pet);
    }
    // Publish the listing only after the corresponding image is available.
    let listing = serde_json::to_vec(&pet).map_err(|_| SAVE_ERROR)?;
    if listing.len() as u64 > MAX_MANIFEST {
        return Err("펫 이름이나 설명이 너무 길어요.".into());
    }
    fs::create_dir_all(dir).map_err(|_| SAVE_ERROR)?;
    save(&dir.join(&pet.id), &sheet)?;
    save(&dir.join(format!("{}.json", pet.id)), &listing)?;
    Ok(pet)
}

pub(crate) fn list(dir: &Path) -> Result<Vec<PetInfo>, String> {
    let files = match fs::read_dir(dir) {
        Ok(files) => files,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(LOAD_ERROR.into()),
    };
    let mut pets: Vec<_> = files
        .flatten()
        .filter_map(|file| {
            let name = file.file_name();
            let id = name.to_str()?.strip_suffix(".json")?;
            if !valid_id(id) || !dir.join(id).is_file() {
                return None;
            }
            let raw = bounded(File::open(file.path()).ok()?, MAX_MANIFEST).ok()?;
            let pet: PetInfo = serde_json::from_slice(&raw).ok()?;
            (pet.id == id && matches!(pet.rows, 9 | 11)).then_some(pet)
        })
        .collect();
    pets.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    Ok(pets)
}

#[tauri::command]
pub(crate) async fn import_desktop_pet(app: AppHandle, path: String) -> Result<PetInfo, String> {
    tauri::async_runtime::spawn_blocking(move || import(&directory(&app)?, Path::new(&path)))
        .await
        .map_err(|_| BAD_ZIP)?
}

#[tauri::command]
pub(crate) async fn desktop_pet_list(app: AppHandle) -> Result<Vec<PetInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || list(&directory(&app)?))
        .await
        .map_err(|_| LOAD_ERROR)?
}

#[tauri::command]
pub(crate) async fn desktop_pet_sheet(
    app: AppHandle,
    id: String,
) -> Result<tauri::ipc::Response, String> {
    if !valid_id(&id) {
        return Err(LOAD_ERROR.into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let file = File::open(directory(&app)?.join(id)).map_err(|_| LOAD_ERROR)?;
        bounded(file, MAX_SHEET)
            .map(tauri::ipc::Response::new)
            .map_err(|_| LOAD_ERROR.to_owned())
    })
    .await
    .map_err(|_| LOAD_ERROR)?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(path: &Path, sheet: &[u8]) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("pet/pet.json", options).unwrap();
        zip.write_all(br#"{"displayName":"Pet","spritesheetPath":"spritesheet.webp"}"#)
            .unwrap();
        zip.start_file("pet/spritesheet.webp", options).unwrap();
        zip.write_all(sheet).unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn original_pack_selects_builtin_without_duplicate_storage() {
        let tmp = tempfile::tempdir().unwrap();
        let archive = tmp.path().join("kit.zip");
        let pets = tmp.path().join("pets");
        pack(&archive, include_bytes!("../../src/pet/kim-pine.webp"));
        let pet = import(&pets, &archive).unwrap();
        assert_eq!((pet.id.as_str(), pet.rows), ("kim-pine", 9));
        assert!(list(&pets).unwrap().is_empty());
    }

    #[test]
    fn imports_extended_sheet_once_and_rejects_an_empty_running_frame() {
        let tmp = tempfile::tempdir().unwrap();
        let archive = tmp.path().join("kit.zip");
        let pets = tmp.path().join("pets");
        let mut sheet = image::RgbaImage::new(1536, 2288);
        for (row, count) in [6, 8, 8, 4, 5, 8, 6, 6, 6, 8, 8].into_iter().enumerate() {
            for col in 0..count {
                sheet.put_pixel(
                    col * 192 + 96,
                    row as u32 * 208 + 104,
                    image::Rgba([64, 64, 64, 255]),
                );
            }
        }
        let encode = |sheet: &image::RgbaImage| {
            let mut data = Cursor::new(Vec::new());
            sheet.write_to(&mut data, ImageFormat::WebP).unwrap();
            data.into_inner()
        };
        let bytes = encode(&sheet);
        pack(&archive, &bytes);
        let pet = import(&pets, &archive).unwrap();
        assert_eq!(fs::read(pets.join(&pet.id)).unwrap(), bytes);
        import(&pets, &archive).unwrap();
        let saved = list(&pets).unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!((saved[0].name.as_str(), saved[0].rows), ("Pet", 11));
        sheet.put_pixel(96, 7 * 208 + 104, image::Rgba([0; 4]));
        pack(&archive, &encode(&sheet));
        assert!(import(&pets, &archive).is_err());
        assert_eq!(list(&pets).unwrap().len(), 1);
    }
}
