//! Only the explicit recommendation action opens the detector.
//! The dialog keeps the revision and detector response that produced the displayed choices.
use super::{rows, Library, SeriesHub, SeriesOption, Shared, Trial};
use crate::library;
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, Model, Rgb8Pixel, SharedPixelBuffer};

type Photo = SharedPixelBuffer<Rgb8Pixel>;
type Result<T> = std::result::Result<T, &'static str>;
const MISSING: &str = "원본 확인 불가 · 레퍼런스 새로고침 필요";

fn decode(root: &std::path::Path, id: &str) -> Option<Photo> {
    use image::ImageDecoder;
    let item = library::refresh(root, id).ok()??;
    let bytes = item.bytes(false).ok()?;
    let mut decoder = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut raw = image::DynamicImage::from_decoder(decoder).ok()?;
    raw.apply_orientation(orientation);
    let rgb = if raw.width().max(raw.height()) > 300 {
        raw.thumbnail(300, 300)
    } else {
        raw
    }
    .into_rgb8();
    Some(SharedPixelBuffer::clone_from_slice(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
    ))
}

fn load(root: &std::path::Path, reply: &str) -> Result<(Value, Vec<Option<Photo>>)> {
    let data: Value = serde_json::from_str(reply).map_err(|_| MISSING)?;
    let images = data["ids"]
        .as_array()
        .ok_or(MISSING)?
        .iter()
        .map(|id| decode(root, id.as_str()?))
        .collect();
    Ok((data, images))
}

pub(super) fn preview(app: &Trial, library: &Library, state: Shared, series: String, id: String) {
    let ui = app.global::<SeriesHub>();
    if !ui.get_dialog().is_empty() || ui.get_target().id.as_str() != id || ui.get_reviewing() {
        return;
    }
    let mut st = state.borrow_mut();
    st.request += 1;
    let ticket = st.request;
    st.preview = Value::Null;
    drop(st);
    ui.set_reviewing(true);
    ui.set_choices(Default::default());
    ui.set_chosen(0);
    ui.set_minimum(1);
    ui.set_added(0);
    ui.set_problem(Default::default());
    ui.set_dialog("recommend".into());
    let Some(root) = library.root.clone() else {
        ui.set_reviewing(false);
        return;
    };
    let key = id.clone();
    let owner = series.clone();
    library.write(
        app,
        move |editor| {
            #[cfg(feature = "home-account")]
            return load(
                &root,
                &editor
                    .inner
                    .edit_series("recommend-preview", &owner, &key, "")?,
            );
            #[cfg(not(feature = "home-account"))]
            {
                let _ = (editor, root, owner, key);
                Err::<(Value, Vec<Option<Photo>>), _>(MISSING)
            }
        },
        move |app, result| {
            let ui = app.global::<SeriesHub>();
            if state.borrow().request != ticket
                || ui.get_dialog() != "recommend"
                || ui.get_target().id.as_str() != id
                || app.get_private_mode()
                || app.get_safe_only()
                || app.get_series_id().as_str() != series
            {
                return;
            }
            ui.set_reviewing(false);
            let (data, images) = match result {
                Ok(value) => value,
                Err(error) => {
                    ui.set_problem(error.into());
                    return;
                }
            };
            ui.set_added(
                data["run"]["assetIds"]
                    .as_array()
                    .map_or(0, |ids| ids.len() as i32),
            );
            ui.set_minimum(data["minimum"].as_i64().unwrap_or(1).max(1) as i32);
            ui.set_choices(rows(images.into_iter().enumerate().map(|(i, img)| {
                SeriesOption {
                    id: data["ids"][i].as_str().unwrap_or_default().into(),
                    name: if img.is_none() {
                        "미리보기 없음"
                    } else {
                        ""
                    }
                    .into(),
                    blocked: img.is_none(),
                    checked: img.is_some(),
                    cover: img.map(Image::from_rgb8).unwrap_or_default(),
                    ..Default::default()
                }
            })));
            ui.set_chosen(ui.get_choices().iter().filter(|r| r.checked).count() as i32);
            state.borrow_mut().preview = data;
        },
    );
}

pub(super) fn mark(app: &Trial, index: i32) {
    let ui = app.global::<SeriesHub>();
    if app.get_private_mode() || app.get_safe_only() || ui.get_reviewing() || ui.get_saving() {
        return;
    }
    let choices = ui.get_choices();
    let Some(mut picked) = choices.row_data(index as usize).filter(|r| !r.blocked) else {
        return;
    };
    if ui.get_dialog() == "recommend" {
        picked.checked = !picked.checked;
        choices.set_row_data(index as usize, picked);
        ui.set_chosen(choices.iter().filter(|r| r.checked).count() as i32);
    }
}

pub(super) fn selection(ui: &SeriesHub, preview: &Value, id: &str) -> Option<String> {
    if ui.get_dialog() != "recommend"
        || ui.get_target().id.as_str() != id
        || ui.get_reviewing()
        || ui.get_chosen() < ui.get_minimum()
    {
        return None;
    }
    let picked = ui
        .get_choices()
        .iter()
        .filter(|r| r.checked && !r.blocked)
        .map(|r| r.id.to_string())
        .collect::<Vec<_>>();
    let mut request = preview["request"].clone();
    let mut regions = preview["regions"].clone();
    regions.as_object_mut()?.retain(|id, _| picked.contains(id));
    request["assetIds"] = json!(picked);
    Some(json!({"request":request,"regions":regions}).to_string())
}
