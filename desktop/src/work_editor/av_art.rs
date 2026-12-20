//! Manual AV artwork editing. Keep the old faces available until the
//! revision- and content-checked save succeeds.
use super::*;
use slint::Image;

const FACES: [(&str, &str); 3] = [("front", "앞표지"), ("spine", "책등"), ("back", "뒤표지")];

#[derive(Default)]
pub(super) struct Artwork {
    input: Value,
    originals: Vec<WorkEntry>,
}

impl Artwork {
    pub(super) fn action(&mut self, ui: &WorkEdit, op: &str, arg: &str) -> Next {
        if op == "submit" {
            if !ui.get_items().iter().any(|entry| entry.marked) {
                return Err("변경할 이미지 선택 필요");
            }
            return call("av-art-save", self.input.clone());
        }
        if op == "av-file" {
            let (face, path) = arg.split_once(':').ok_or("이미지 파일 선택 필요")?;
            if !FACES.iter().any(|&(key, _)| key == face) {
                return Err("표지 위치 확인 필요");
            }
            return call("av-file", json!({"face":face,"path":path}));
        }
        if op == "pick" {
            let (action, face) = arg.split_once(':').ok_or("표지 위치 확인 필요")?;
            let index = FACES
                .iter()
                .position(|&(key, _)| key == face)
                .ok_or("표지 위치 확인 필요")?;
            let mut entry = self
                .originals
                .get(index)
                .ok_or("재킷 다시 열기 필요")?
                .clone();
            match action {
                "keep" => self.input[face] = json!({"kind":"keep"}),
                "clear" => {
                    self.input[face] = json!({"kind":"clear"});
                    entry.art = Image::default();
                    entry.value = "제거 예정".into();
                    entry.marked = true;
                }
                _ => return Ok(None),
            }
            ui.get_items().set_row_data(index, entry);
            ui.set_notice("".into());
        }
        Ok(None)
    }

    fn open(&mut self, ui: &WorkEdit, meta: Value, images: Vec<Image>) {
        self.input = json!({"expectedRevision":meta["revision"]});
        self.originals = FACES
            .iter()
            .zip(images)
            .map(|(&(face, title), image)| {
                self.input[face] = json!({"kind":"keep"});
                let present = meta[format!("{face}Id")].is_string();
                let label = if !present {
                    "이미지 없음"
                } else if image.size().width == 0 {
                    "기존 이미지 · 미리보기 없음"
                } else {
                    "기존 이미지"
                };
                WorkEntry {
                    art: image,
                    hint: face.into(),
                    initial: present,
                    marked: false,
                    ..row(&format!("face:{face}"), title, label)
                }
            })
            .collect();
        show(
            ui,
            "av-art",
            "재킷 이미지",
            "선택 면 저장",
            self.originals.clone(),
        );
    }

    fn preview(&mut self, ui: &WorkEdit, meta: Value, image: Image) {
        let face = text(&meta["surface"]);
        let Some(index) = FACES.iter().position(|&(key, _)| key == face) else {
            return;
        };
        let Some(mut entry) = self.originals.get(index).cloned() else {
            return;
        };
        entry.value = format!("교체 예정  ·  {} × {} px", meta["width"], meta["height"]).into();
        entry.art = image;
        entry.marked = true;
        self.input[face] = meta["choice"].clone();
        ui.get_items().set_row_data(index, entry);
        ui.set_notice("".into());
    }
}

impl Session {
    pub(super) fn av_artwork(self: &Rc<Self>, app: &Trial, op: &'static str, data: Value) {
        let id = self.state.borrow().id().to_owned();
        let session = self.clone();
        self.library.write(
            app,
            move |db| {
                if op == "av-file" {
                    let (meta, bytes) = db
                        .inner
                        .pc_av_preview(text(&data["path"]), text(&data["face"]))?;
                    let pixels = crate::works::decode_image(&bytes, 360, false)
                        .ok_or("이미지 미리보기 실패")?;
                    Ok((meta, vec![Some(pixels)]))
                } else {
                    let meta = db.inner.pc_work("av-art", &id, Value::Null)?;
                    let images = FACES
                        .iter()
                        .map(|(key, _)| {
                            let bytes = db
                                .inner
                                .pc_av_cover_thumb(meta[format!("{key}Id")].as_str()?)?;
                            crate::works::decode_image(&bytes, 360, false)
                        })
                        .collect();
                    Ok((meta, images))
                }
            },
            move |app, result| {
                let ui = app.global::<WorkEdit>();
                ui.set_busy(false);
                if !ui.get_opened() || app.get_private_mode() || app.get_safe_only() {
                    return;
                }
                let (meta, images) = match result {
                    Ok(v) => v,
                    Err(e) => {
                        ui.set_notice(e.into());
                        return;
                    }
                };
                let mut state = session.state.borrow_mut();
                let mut images = images
                    .into_iter()
                    .map(|p| p.map(Image::from_rgba8).unwrap_or_default());
                if op == "av-file" {
                    if let Some(image) = images.next() {
                        state.artwork.preview(&ui, meta, image);
                    }
                } else {
                    state.artwork.open(&ui, meta, images.collect());
                }
            },
        );
    }
}
