//! A portrait is a separate revisioned edit. Never turn a dropped cover into a normal import.
use super::*;

#[derive(Default)]
pub(super) struct Portrait {
    target: String,
    series: Value,
    images: Value,
    current: String,
    after: Vec<String>,
    next: String,
    requested: Vec<String>,
}

#[cfg(windows)]
pub(in crate::work_editor) fn clipboard_png() -> Result<Vec<u8>, &'static str> {
    use clipboard_win::{formats, get_clipboard, register_format};
    if let Some(png) = register_format("PNG") {
        if let Ok(bytes) = get_clipboard::<Vec<u8>, _>(formats::RawData(png.get())) {
            if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Ok(bytes);
            }
        }
    }
    let bytes: Vec<u8> = get_clipboard(formats::Bitmap).map_err(|_| "클립보드에 이미지 없음")?;
    bitmap_png(&bytes)
}

fn bitmap_png(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    if bytes.len() > 64 * 1024 * 1024 {
        return Err("클립보드 이미지 최대 64MB");
    }
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Bmp)
        .map_err(|_| "클립보드 이미지 확인 필요")?;
    let mut result = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut result, image::ImageFormat::Png)
        .map_err(|_| "클립보드 이미지 변환 실패")?;
    Ok(result.into_inner())
}

impl Portrait {
    fn request(&self) -> Next {
        call(
            "favorite-files",
            json!({"target":self.target,"series":self.series,"after":self.requested.last()}),
        )
    }
    pub(super) fn loaded(&mut self, ui: &WorkEdit, op: &str, v: Value) {
        if op == "favorite-files" {
            self.after.clone_from(&self.requested);
            self.images = v["images"].clone();
            self.next = display(&v["next"]);
            if self.current.is_empty() {
                self.current = display(&self.images[0]);
            }
        } else {
            self.current = display(&v);
            ui.set_portrait_y(50.);
        }
        self.draw(ui);
    }
    fn draw(&self, ui: &WorkEdit) {
        let mut entries = Vec::new();
        let mut selected = 0;
        let mut add = |id: &str| {
            if id.is_empty() {
                return;
            }
            if id == self.current {
                selected = entries.len() as i32;
            }
            entries.push(WorkEntry {
                hint: id.into(),
                key: format!("image:{id}").into(),
                ..Default::default()
            });
        };
        if !contains(&self.images, &self.current) {
            add(&self.current);
        }
        for v in list(&self.images) {
            add(text(v));
        }
        show(ui, "favorite-cover", "대표 이미지", "바꾸기", entries);
        ui.set_portrait_index(selected);
        ui.set_portrait_next(!self.next.is_empty());
        ui.set_portrait_previous(!self.after.is_empty());
    }
}

impl Links {
    pub(super) fn open_portrait(&mut self, ui: &WorkEdit) -> Next {
        let f = &self.favorite;
        let key = text(&f["characterId"]);
        let manual = key.starts_with("manual-");
        let source = if manual {
            &Value::Null
        } else {
            find(&self.data["targets"], "id", key).ok_or("연결된 캐릭터 확인 필요")?
        };
        self.portrait = Portrait {
            target: key.into(),
            series: source["series"].clone(),
            current: f["coverAssetId"]
                .as_str()
                .unwrap_or_else(|| text(&source["thumbnail"]))
                .into(),
            ..Default::default()
        };
        ui.set_portrait_manual(manual);
        ui.set_portrait_y(f["coverY"].as_f64().unwrap_or(50.) as f32);
        self.portrait.draw(ui);
        if manual {
            Ok(None)
        } else {
            self.portrait.request()
        }
    }

    pub(super) fn portrait_action(&mut self, ui: &WorkEdit, op: &str, arg: &str) -> Next {
        if op == "submit" {
            let r = ui
                .get_items()
                .row_data(ui.get_portrait_index() as usize)
                .filter(|r| r.art.size().width > 0)
                .ok_or("대표 이미지 선택 필요")?;
            return self.change(json!([{"op":"update","id":self.portrait.target,
                "set":{"coverAssetId":r.hint.as_str(),"coverY":ui.get_portrait_y().clamp(0.,100.)}}]));
        }
        if ui.get_portrait_manual() {
            match (op, arg) {
                ("portrait-drop", path) => return call("portrait-file", json!(path)),
                ("pick", "paste") => return call("portrait-paste", Value::Null),
                ("pick", "file") => {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("이미지", &["png", "jpg", "jpeg", "jfif", "webp"])
                        .pick_file()
                    {
                        return call("portrait-file", json!(path));
                    }
                }
                _ => {}
            }
        } else if op == "pick" {
            let p = &mut self.portrait;
            p.requested.clone_from(&p.after);
            if arg == "next" && !p.next.is_empty() {
                p.requested.push(p.next.clone());
                return p.request();
            }
            if arg == "previous" && p.requested.pop().is_some() {
                return p.request();
            }
            if let Some(i) = ui.get_items().iter().position(|r| r.key == arg) {
                p.current = ui.get_items().row_data(i).unwrap().hint.to_string();
                ui.set_portrait_index(i as i32);
                ui.set_portrait_y(50.);
            }
        }
        Ok(None)
    }
}

pub(super) async fn check_portraits(
    app: &Trial,
    folder: &std::path::Path,
    state: &mut State,
    cover: &str,
) {
    let root = folder.join("asset-edits");
    let ui = app.global::<WorkEdit>();
    state.action(app, "pick", "scope:").unwrap();
    state.action(app, "pick", "favorite:manual-1").unwrap();
    state.action(app, "pick", "portrait").unwrap();
    assert!(ui.get_portrait_manual());
    let source = folder.join("portrait.png");
    let pixels = image::RgbImage::from_fn(96, 164, |x, y| {
        image::Rgb([174, 40 + x as u8, 24 + y as u8])
    });
    pixels.save(&source).unwrap();
    let (op, path) = state
        .action(app, "portrait-drop", source.to_str().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(op, "portrait-file");
    let editor = crate::home_notes::Editor::for_assets(&root).unwrap();
    let id = editor
        .inner
        .pc_import_portrait(std::path::Path::new(text(&path)))
        .unwrap();
    assert!(source.exists());
    let mut bitmap = std::io::Cursor::new(Vec::new());
    pixels
        .write_to(&mut bitmap, image::ImageFormat::Bmp)
        .unwrap();
    let png = bitmap_png(bitmap.get_ref()).unwrap();
    let pasted = editor.inner.pc_paste_portrait(&png).unwrap();
    drop(editor);
    assert!(
        crate::library::review_images(&root, &[text(&id), text(&pasted)])
            .unwrap()
            .is_empty()
    );
    assert!(crate::library::favorite_images(&root, &[text(&pasted)])
        .unwrap()
        .contains_key(text(&pasted)));
    state.result(app, &ui, op, id.clone()).unwrap();
    let preview = media::Preview::default();
    for manual in [true, false] {
        if !manual {
            state.action(app, "pick", "favorite:c").unwrap();
            let (query, data) = state.action(app, "pick", "portrait").unwrap().unwrap();
            assert_eq!(query, "favorite-files");
            assert_eq!(data["target"], "c");
            state
                .result(app, &ui, query, json!({"images":[cover],"next":null}))
                .unwrap();
            state
                .action(app, "pick", &format!("image:{cover}"))
                .unwrap();
        }
        preview.thumbs(app, Some(root.clone()));
        for _ in 0..100 {
            if ui.get_items().iter().any(|r| r.art.size().width > 0) {
                break;
            }
            crate::bench::delay(20).await;
        }
        ui.set_portrait_y(24.);
        if manual {
            crate::scenario::capture(app, &folder.join("favorite-cover.jpg"));
        }
        let (change, payload) = state.action(app, "submit", "").unwrap().unwrap();
        assert_eq!(change, "favorite-change");
        let set = &payload["commands"][0]["set"];
        assert_eq!(set["coverY"], 24.);
        assert_eq!(set["coverAssetId"], if manual { text(&id) } else { cover });
        state.action(app, "back", "").unwrap();
        assert_eq!(ui.get_page(), "profile");
        state.action(app, "back", "").unwrap();
        assert_eq!(ui.get_page(), "favorite-grid");
    }
    println!("Manual cover, pasted bitmap, private import, linked selection and focus passed");
}
