//! Only the explicit person check and recommendation actions open the detector.
//! The dialog keeps the revision and detector response that produced the displayed choices.
use super::{rows, Library, SeriesHub, SeriesOption, Shared, Trial};
use crate::library;
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, Model, Rgb8Pixel, SharedPixelBuffer};

type Photo = SharedPixelBuffer<Rgb8Pixel>;
type Result<T> = std::result::Result<T, &'static str>;
const MISSING: &str = "원본 확인 불가 · 레퍼런스 새로고침 필요";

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
        if data["rows"].as_array().is_none_or(Vec::is_empty) {
            return Err(MISSING);
        }
        Vec::new()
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
    let origin = ui.get_dialog();
    let creating = op == "reference-new-preview";
    let expected = match op {
        "reference-new-preview" => "manual",
        "reference-add-preview" => "reference-add",
        _ => "character",
    };
    if origin != expected || (!creating && ui.get_target().id.as_str() != id) || ui.get_reviewing()
    {
        return;
    }
    let person = op != "recommend-preview";
    let source = if op == "reference-preview" {
        let Ok(index) = value.parse::<usize>() else {
            return;
        };
        let Some(row) = ui.get_refs().row_data(index) else {
            return;
        };
        row.id.to_string()
    } else if expected != "character" {
        if creating {
            if value.trim().is_empty() {
                return;
            }
            ui.set_target(super::SeriesCard {
                id: id.as_str().into(),
                name: value.trim().into(),
                ..Default::default()
            });
        }
        json!(state.borrow().selection).to_string()
    } else {
        String::new()
    };
    let focus = (op == "reference-preview").then(|| source.clone());
    ui.set_origin(origin);
    ui.set_ref_total(0);
    ui.set_ref_page(0);
    ui.set_original_index(-1);
    ui.set_ref_status(Default::default());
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
            let (data, images) = match result {
                Ok(value) => value,
                Err(error) => {
                    ui.set_problem(error.into());
                    return;
                }
            };
            if person {
                let list = data["rows"].as_array().unwrap();
                let index = if let Some(asset) = focus {
                    let Some(i) = list.iter().position(|r| r["assetId"] == asset) else {
                        ui.set_problem(MISSING.into());
                        return;
                    };
                    i
                } else {
                    pending(&data, None).unwrap_or_else(|| {
                        list.iter()
                            .position(|r| {
                                state
                                    .borrow()
                                    .selection
                                    .iter()
                                    .any(|id| r["assetId"] == *id)
                            })
                            .unwrap_or(0)
                    })
                };
                ui.set_ref_total(list.len() as i32);
                state.borrow_mut().preview = data;
                ui.invoke_page(index as i32);
                return;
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

fn requires_person(row: &Value) -> bool {
    row["boxes"].as_array().is_some_and(|v| v.len() > 1)
        || row["otherCharacters"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
}

fn chosen(data: &Value, row: &Value) -> Option<usize> {
    let id = row["assetId"].as_str()?;
    let draft = &data["regions"][id];
    let index = if !draft.is_null() {
        row["boxes"]
            .as_array()?
            .iter()
            .position(|b| *b == draft["bounds"])?
    } else {
        match row["state"].as_str()? {
            "selected" | "single" => row["selectedIndex"].as_u64()? as usize,
            "automatic" if !requires_person(row) => row["automaticIndex"].as_u64()? as usize,
            _ => return None,
        }
    };
    (!row["takenBoxes"]
        .as_array()
        .is_some_and(|boxes| boxes.iter().any(|b| b["index"] == index)))
    .then_some(index)
}

// Multiple detected people and shared photos always require a choice.
// Other unresolved references are optional once six are usable.
fn pending(data: &Value, skip: Option<usize>) -> Option<usize> {
    let list = data["rows"].as_array()?;
    let unresolved = |i: usize| Some(i) != skip && chosen(data, &list[i]).is_none();
    (0..list.len())
        .find(|&i| requires_person(&list[i]) && unresolved(i))
        .or_else(|| {
            if list.iter().filter(|r| chosen(data, r).is_some()).count() >= 6 {
                return None;
            }
            (0..list.len()).find(|&i| {
                unresolved(i) && list[i]["boxes"].as_array().is_some_and(|b| !b.is_empty())
            })
        })
}

fn status(ui: &SeriesHub, data: &Value, row: &Value) {
    let list = data["rows"].as_array().unwrap();
    let required = list
        .iter()
        .filter(|r| requires_person(r) && chosen(data, r).is_none())
        .count();
    let picked = data["regions"].as_object().unwrap().len();
    ui.set_chosen(i32::from(
        required == 0 && (ui.get_origin() != "character" || picked > 0),
    ));
    let usable = list.iter().filter(|r| chosen(data, r).is_some()).count();
    let detail = if required > 0 {
        format!("공유 이미지 {required}장에 인물 지정 필요")
    } else if row["boxes"].as_array().is_none_or(Vec::is_empty) {
        "인물을 찾을 수 없음".into()
    } else if chosen(data, row).is_some() {
        "선택한 인물 변경 가능".into()
    } else if row["state"] == "stale_region" {
        "저장된 영역 변경 · 다시 선택 필요".into()
    } else {
        "이 캐릭터에 해당하는 인물 한 명 선택".into()
    };
    ui.set_ref_status(
        format!("사용 가능 {usable}장   ·   직접 지정 {picked}장   ·   {detail}").into(),
    );
}

pub(super) fn page(app: &Trial, state: Shared, root: Option<std::path::PathBuf>, index: i32) {
    let ui = app.global::<SeriesHub>();
    if ui.get_dialog() != "reference"
        || ui.get_saving()
        || ui.get_reviewing()
        || app.get_safe_only()
        || app.get_private_mode()
    {
        return;
    }
    let Some(root) = root else {
        return;
    };
    let mut st = state.borrow_mut();
    let Some(r) = st.preview["rows"].get(index as usize).cloned() else {
        return;
    };
    let asset = r["assetId"].as_str().unwrap().to_owned();
    let selected = chosen(&st.preview, &r);
    let owner = st.owner.clone();
    let target = ui.get_target().id;
    st.request += 1;
    let ticket = st.request;
    drop(st);
    ui.set_reviewing(true);
    ui.set_ref_page(index);
    ui.set_chosen(0);
    ui.set_photo(Default::default());
    ui.set_choices(Default::default());
    ui.set_problem(Default::default());
    ui.set_original_index(-1);
    let weak = app.as_weak();
    let (send, receive) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = send.send(decode(&root, &asset, true));
    });
    slint::spawn_local(async move {
        let photo = receive.await.ok().flatten();
        let Some(app) = weak.upgrade() else {
            return;
        };
        let ui = app.global::<SeriesHub>();
        let st = state.borrow();
        if st.request != ticket
            || app.get_private_mode()
            || app.get_safe_only()
            || app.get_series_id().as_str() != owner
            || ui.get_target().id != target
            || ui.get_dialog() != "reference"
        {
            return;
        }
        ui.set_reviewing(false);
        let Some(photo) = photo else {
            ui.set_problem(MISSING.into());
            return;
        };
        ui.set_photo(Image::from_rgb8(photo));
        if ui.get_origin() == "character" && st.preview["regions"].as_object().unwrap().is_empty() {
            if let Some(i) = ui
                .get_refs()
                .iter()
                .position(|item| r["assetId"] == item.id.as_str())
            {
                ui.set_original_index(i as i32);
            }
        }
        let coord = |v: &Value| v.as_u64().unwrap_or_default() as f32;
        let width = coord(&r["width"]).max(1.);
        let height = coord(&r["height"]).max(1.);
        ui.set_choices(rows(r["boxes"].as_array().unwrap().iter().enumerate().map(
            |(i, b)| {
                let taken = r["takenBoxes"]
                    .as_array()
                    .and_then(|list| list.iter().find(|v| v["index"] == i));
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
                    checked: selected == Some(i),
                    blocked: taken.is_some(),
                    left: coord(&b[0]) / width,
                    top: coord(&b[1]) / height,
                    span_x: (coord(&b[2]) - coord(&b[0])) / width,
                    span_y: (coord(&b[3]) - coord(&b[1])) / height,
                    ..Default::default()
                }
            },
        )));
        status(&ui, &st.preview, &r);
    })
    .unwrap();
}

pub(super) fn mark(app: &Trial, state: &Shared, index: i32) {
    let ui = app.global::<SeriesHub>();
    if app.get_private_mode() || app.get_safe_only() || ui.get_reviewing() || ui.get_saving() {
        return;
    }
    let choices = ui.get_choices();
    let Some(mut picked) = choices.row_data(index as usize).filter(|r| !r.blocked) else {
        return;
    };
    if ui.get_dialog() == "reference" {
        let mut st = state.borrow_mut();
        let data = &mut st.preview;
        let page = ui.get_ref_page() as usize;
        let row = data["rows"][page].clone();
        let asset = row["assetId"].as_str().unwrap();
        let advance = chosen(data, &row).is_none();
        data["regions"][asset] = json!({"bounds":row["boxes"][index as usize],"contentHash":row["contentHash"],"baselineFingerprint":row["baselineFingerprint"]});
        let next = pending(data, Some(page)).filter(|_| advance);
        ui.set_original_index(-1);
        status(&ui, data, &row);
        drop(st);
        if let Some(next) = next {
            ui.invoke_page(next as i32);
            return;
        }
        for (i, mut row) in choices.iter().enumerate() {
            row.checked = i == index as usize;
            choices.set_row_data(i, row);
        }
    } else if ui.get_dialog() == "recommend" {
        picked.checked = !picked.checked;
        choices.set_row_data(index as usize, picked);
        ui.set_chosen(choices.iter().filter(|r| r.checked).count() as i32);
    }
}

pub(super) fn selection(ui: &SeriesHub, preview: &Value, op: &str, id: &str) -> Option<String> {
    if ui.get_target().id.as_str() != id || ui.get_reviewing() || ui.get_chosen() < ui.get_minimum()
    {
        return None;
    }
    if ui.get_dialog() == "reference" {
        let creating = ui.get_origin() == "manual";
        if op
            != if creating {
                "reference-new"
            } else {
                "reference-bind"
            }
        {
            return None;
        }
        return Some(json!({"revision":preview["revision"],"setHash":preview["setHash"],"assetIds":preview["assetIds"],"displayName":ui.get_target().name.as_str(),"regions":preview["regions"]}).to_string());
    }
    let picked = ui
        .get_choices()
        .iter()
        .filter(|r| r.checked && !r.blocked)
        .map(|r| r.id.to_string())
        .collect::<Vec<_>>();
    if op != "recommend" || ui.get_dialog() != "recommend" {
        return None;
    }
    let mut request = preview["request"].clone();
    let mut regions = preview["regions"].clone();
    regions.as_object_mut()?.retain(|id, _| picked.contains(id));
    request["assetIds"] = json!(picked);
    Some(json!({"request":request,"regions":regions}).to_string())
}
