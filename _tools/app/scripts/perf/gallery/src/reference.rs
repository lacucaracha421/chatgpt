//! Only the explicit person check and recommendation actions open the detector.
//! The dialog keeps the revision and detector response that produced the displayed choices.
use super::{rows, Library, SeriesHub, SeriesOption, Shared, Trial};
use crate::library;
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, Model, Rgb8Pixel, SharedPixelBuffer};

type Photo = SharedPixelBuffer<Rgb8Pixel>;
type Result<T> = std::result::Result<T, &'static str>;
const MISSING: &str = "원본을 확인할 수 없어요. 레퍼런스를 새로고침해 주세요.";

fn decode(root: &std::path::Path, id: &str, photo: bool) -> Option<Photo> {
    use image::ImageDecoder;
    let item = library::refresh(root, id).ok()??;
    let bytes = item.bytes(photo).ok()?;
    let mut decoder = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut raw = image::DynamicImage::from_decoder(decoder).ok()?;
    raw.apply_orientation(orientation);
    let limit = if photo { 1600 } else { 300 };
    let rgb = if raw.width().max(raw.height()) > limit {
        raw.thumbnail(limit, limit)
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

fn load(root: &std::path::Path, reply: &str, person: bool) -> Result<(Value, Vec<Option<Photo>>)> {
    let data: Value = serde_json::from_str(reply).map_err(|_| MISSING)?;
    let images = if person {
        let id = data["row"]["assetId"].as_str().ok_or(MISSING)?;
        vec![Some(decode(root, id, true).ok_or(MISSING)?)]
    } else {
        data["ids"]
            .as_array()
            .ok_or(MISSING)?
            .iter()
            .map(|id| decode(root, id.as_str()?, false))
            .collect()
    };
    Ok((data, images))
}

pub(super) fn preview(
    app: &Trial,
    library: &Library,
    state: Shared,
    op: &str,
    series: String,
    id: String,
    value: &str,
) {
    let ui = app.global::<SeriesHub>();
    if ui.get_dialog() != "character" || ui.get_target().id.as_str() != id || ui.get_reviewing() {
        return;
    }
    let person = op == "reference-preview";
    let source = if person {
        let Ok(index) = value.parse::<usize>() else {
            return;
        };
        let Some(row) = ui.get_refs().row_data(index) else {
            return;
        };
        ui.set_original_index(index as i32);
        row.id.to_string()
    } else {
        String::new()
    };
    let dialog = if person { "reference" } else { "recommend" };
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
    ui.set_photo(Default::default());
    ui.set_problem(Default::default());
    ui.set_dialog(dialog.into());
    let Some(root) = library.root.clone() else {
        ui.set_reviewing(false);
        return;
    };
    let op = op.to_owned();
    let key = id.clone();
    let owner = series.clone();
    library.write(
        app,
        move |editor| {
            #[cfg(feature = "home-account")]
            return load(
                &root,
                &editor.inner.edit_series(&op, &owner, &key, &source)?,
                person,
            );
            #[cfg(not(feature = "home-account"))]
            {
                let _ = (editor, root, op, owner, key, source);
                Err::<(Value, Vec<Option<Photo>>), _>(MISSING)
            }
        },
        move |app, result| {
            let ui = app.global::<SeriesHub>();
            if state.borrow().request != ticket
                || ui.get_dialog() != dialog
                || ui.get_target().id.as_str() != id
                || app.get_private_mode()
                || app.get_safe_only()
                || app.get_series_id().as_str() != series
            {
                return;
            }
            ui.set_reviewing(false);
            let (data, mut images) = match result {
                Ok(value) => value,
                Err(error) => {
                    ui.set_problem(error.into());
                    return;
                }
            };
            if person {
                ui.set_photo(Image::from_rgb8(images.pop().flatten().unwrap()));
                let r = &data["row"];
                let coord = |v: &Value| v.as_u64().unwrap_or_default() as f32;
                let width = coord(&r["width"]).max(1.);
                let height = coord(&r["height"]).max(1.);
                let boxes = r["boxes"].as_array().unwrap();
                let selected = r["selectedIndex"].as_u64();
                ui.set_choices(rows(boxes.iter().enumerate().map(|(i, b)| {
                    let taken = r["takenBoxes"]
                        .as_array()
                        .and_then(|list| list.iter().find(|v| v["index"] == i));
                    let selected = selected == Some(i as u64) && taken.is_none();
                    let name = if let Some(t) = taken {
                        t["character"].as_str().unwrap_or("다른 캐릭터")
                    } else if r["suggestedIndex"] == i || r["automaticIndex"] == i {
                        "추천"
                    } else {
                        ""
                    };
                    SeriesOption {
                        id: i.to_string().into(),
                        name: name.into(),
                        checked: selected,
                        blocked: taken.is_some(),
                        left: coord(&b[0]) / width,
                        top: coord(&b[1]) / height,
                        span_x: (coord(&b[2]) - coord(&b[0])) / width,
                        span_y: (coord(&b[3]) - coord(&b[1])) / height,
                        ..Default::default()
                    }
                })));
            } else {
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
            }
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
    if !choices.row_data(index as usize).is_some_and(|r| !r.blocked) {
        return;
    }
    for (i, mut row) in choices.iter().enumerate() {
        if ui.get_dialog() == "reference" {
            row.checked = i == index as usize;
        } else if i == index as usize {
            row.checked = !row.checked;
        } else {
            continue;
        }
        choices.set_row_data(i, row);
    }
    ui.set_chosen(choices.iter().filter(|r| r.checked).count() as i32);
}

pub(super) fn selection(ui: &SeriesHub, preview: &Value, op: &str, id: &str) -> Option<String> {
    if ui.get_target().id.as_str() != id || ui.get_reviewing() || ui.get_chosen() < ui.get_minimum()
    {
        return None;
    }
    let picked = ui
        .get_choices()
        .iter()
        .filter(|r| r.checked && !r.blocked)
        .map(|r| r.id.to_string())
        .collect::<Vec<_>>();
    if op == "reference-bind" && ui.get_dialog() == "reference" {
        let i = picked.first()?.parse::<usize>().ok()?;
        let row = &preview["row"];
        let asset = row["assetId"].as_str()?;
        let region = json!({"bounds":row["boxes"][i],"contentHash":row["contentHash"],"baselineFingerprint":row["baselineFingerprint"]});
        return Some(json!({"revision":preview["revision"],"setHash":preview["setHash"],"regions":{(asset):region}}).to_string());
    }
    if op != "recommend" || ui.get_dialog() != "recommend" {
        return None;
    }
    let mut request = preview["request"].clone();
    let mut regions = preview["regions"].clone();
    regions.as_object_mut()?.retain(|id, _| picked.contains(id));
    request["assetIds"] = json!(picked);
    Some(json!({"request":request,"regions":regions}).to_string())
}
