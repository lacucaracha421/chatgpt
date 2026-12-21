//! Preview decoded pixels off the UI thread. The final request uses the
//! source dimensions and the same per-face choices as the shared writer.
use super::*;
use crate::AvJacket;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

type Pixels = SharedPixelBuffer<Rgba8Pixel>;
const FACES: [(&str, &str); 3] = [("front", "앞표지"), ("spine", "책등"), ("back", "뒤표지")];

pub(in crate::work_editor::av_inbox) struct Draft {
    index: usize,
    key: Value,
    split: [i32; 2],
    modes: [i32; 3],
}

impl Draft {
    pub(super) fn append(&self, request: &mut Value, summary: &mut Vec<String>) {
        if self.key.is_string() {
            request["jacketKey"] = self.key.clone();
        }
        request["split"] = json!({"x1":self.split[0],"x2":self.split[1]});
        for ((key, label), mode) in FACES.into_iter().zip(self.modes) {
            if mode == 0 {
                continue;
            }
            request["surfaces"][key] = json!(if mode == 1 { "candidate" } else { "clear" });
            summary.push(format!(
                "{label}  ·  {}",
                if mode == 1 {
                    "후보 사용"
                } else {
                    "기존 이미지 제거"
                }
            ));
        }
    }
}

fn clear(j: &AvJacket) {
    j.set_photo(Image::default());
    j.set_borrowed(Image::default());
    j.set_old_front(Image::default());
    j.set_old_back(Image::default());
    j.set_old_spine(Image::default());
}

fn number(v: &Value) -> i32 {
    v.as_u64().and_then(|n| i32::try_from(n).ok()).unwrap_or(0)
}

impl Inbox {
    pub(in crate::work_editor::av_inbox) fn load_choice(&self, other: Option<usize>) -> Next {
        let c = &self.candidate;
        let choices = list(&c["jackets"]);
        let index = other
            .or_else(|| self.choice.jacket.as_ref().map(|d| d.index))
            .unwrap_or_else(|| {
                choices
                    .iter()
                    .position(|j| j["chosen"] == true)
                    .unwrap_or(0)
            });
        let entry = if choices.is_empty() {
            c
        } else {
            choices.get(index).ok_or("재킷 선택 필요")?
        };
        let covers = if self.choice.new {
            &Value::Null
        } else {
            &c["current"]["covers"]
        };
        call(
            "av-jacket",
            json!({
                "id":self.selected,"index":index,"count":choices.len().max(1),"switching":other.is_some(),
                "key":entry["key"],"split":entry["defaultSplit"],"borrow":entry["spineSource"],
                "width":entry["width"].as_u64().or(c["jacketWidth"].as_u64()),
                "height":entry["height"].as_u64().or(c["jacketHeight"].as_u64()),
                "covers":[covers["frontId"],covers["spineId"],covers["backId"]]
            }),
        )
    }

    pub(in crate::work_editor) fn jacket_action(
        &mut self,
        app: &Trial,
        ui: &WorkEdit,
        op: &str,
        arg: &str,
    ) -> Next {
        let j = app.global::<AvJacket>();
        if op == "pick" {
            let index = match arg {
                "prev-jacket" => j.get_index() - 1,
                "next-jacket" => j.get_index() + 1,
                _ => return Ok(None),
            };
            if index >= 0 && index < j.get_count() {
                return self.load_choice(Some(index as usize));
            }
        }
        if op == "submit" {
            let index = j.get_index() as usize;
            let key = list(&self.candidate["jackets"])
                .get(index)
                .map(|v| v["key"].clone())
                .unwrap_or_default();
            let effective =
                |mode: i32, available: bool| if mode == 1 && !available { 0 } else { mode };
            let draft = Draft {
                index,
                key,
                split: [j.get_x1(), j.get_x2()],
                modes: [
                    j.get_front(),
                    effective(j.get_spine(), j.get_spine_ok()),
                    effective(j.get_back(), j.get_wrap()),
                ],
            };
            if let Some(f) = self.choice.form.iter_mut().find(|f| f.key == "jacket") {
                let n = draft.modes.iter().filter(|&&m| m != 0).count();
                f.value = format!("{n}면 변경 예정  ·  다시 편집").into();
                f.marked = n > 0;
            }
            self.choice.jacket = Some(draft);
        }
        if matches!(op, "submit" | "back") {
            clear(&j);
            self.choice.show(ui);
        }
        Ok(None)
    }
}

struct Preview {
    photo: Pixels,
    borrowed: Option<Pixels>,
    previous: [Option<Pixels>; 3],
}

fn preview(bytes: &[u8], w: i32, h: i32) -> Result<Pixels, &'static str> {
    let size = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()
        .and_then(|r| r.into_dimensions().ok())
        .ok_or("재킷 크기 확인 실패")?;
    if size != (w as u32, h as u32) {
        return Err("재킷 변경됨 · 다시 확인 필요");
    }
    crate::works::decode_image(bytes, 2048, false).ok_or("재킷 이미지 표시 실패")
}

fn strip(bytes: &[u8], meta: &Value) -> Option<Pixels> {
    let w = number(&meta["width"]);
    let im = preview(bytes, w, number(&meta["height"])).ok()?;
    let x = |k: &str| (number(&meta[k]) as i64 * im.width() as i64 / w as i64) as u32;
    let (a, b) = (x("x1"), x("x2"));
    if a >= b || b > im.width() {
        return None;
    }
    let mut out = Pixels::new(b - a, im.height());
    for (dst, src) in out
        .make_mut_slice()
        .chunks_mut((b - a) as usize)
        .zip(im.as_slice().chunks(im.width() as usize))
    {
        dst.copy_from_slice(&src[a as usize..b as usize]);
    }
    Some(out)
}

impl State {
    pub(in crate::work_editor) fn clear_jacket(&self, app: &Trial) {
        clear(&app.global::<AvJacket>());
    }
}

impl Session {
    pub(in crate::work_editor) fn load_jacket(self: &Rc<Self>, app: &Trial, params: Value) {
        let session = self.clone();
        let input = params.clone();
        self.library.write(
            app,
            move |db| {
                let id = text(&input["id"]);
                let key = input["key"].as_str();
                let bytes = db.inner.pc_av_jacket(id, key, false)?;
                let photo = preview(&bytes, number(&input["width"]), number(&input["height"]))?;
                let borrowed = if input["borrow"].is_object() {
                    db.inner
                        .pc_av_jacket(id, key, true)
                        .ok()
                        .and_then(|b| strip(&b, &input["borrow"]))
                } else {
                    None
                };
                let previous = std::array::from_fn(|i| {
                    let bytes = db.inner.pc_av_cover_thumb(input["covers"][i].as_str()?)?;
                    crate::works::decode_image(&bytes, 256, false)
                });
                Ok(Preview {
                    photo,
                    borrowed,
                    previous,
                })
            },
            move |app, result| {
                let ui = app.global::<WorkEdit>();
                ui.set_busy(false);
                if !ui.get_opened() || app.get_private_mode() || app.get_safe_only() {
                    return;
                }
                let state = session.state.borrow();
                let Some(inbox) = state.inbox.as_ref().filter(|b| b.selected == params["id"])
                else {
                    return;
                };
                let data = match result {
                    Ok(v) => v,
                    Err(e) => {
                        ui.set_notice(e.into());
                        return;
                    }
                };
                let j = app.global::<AvJacket>();
                j.set_photo(Image::from_rgba8(data.photo));
                let thumb = |p: Option<Pixels>| p.map(Image::from_rgba8).unwrap_or_default();
                j.set_borrowed(thumb(data.borrowed));
                let [front, spine, back] = data.previous;
                j.set_old_front(thumb(front));
                j.set_old_spine(thumb(spine));
                j.set_old_back(thumb(back));
                let width = number(&params["width"]);
                let split = &params["split"];
                let wrap = split["isWrap"] == true && width >= 3;
                let x1 = number(&split["x1"]);
                let x2 = number(&split["x2"]);
                let first = if wrap { x1.clamp(1, width - 2) } else { 0 };
                let second = if wrap {
                    x2.clamp(first + 1, width - 1)
                } else {
                    0
                };
                j.set_pixels(width);
                j.set_lines(number(&params["height"]));
                j.set_index(number(&params["index"]));
                j.set_count(number(&params["count"]));
                j.set_first(first);
                j.set_second(second);
                j.set_x1(first);
                j.set_x2(second);
                j.set_wrap(wrap);
                j.set_joined(wrap && x1 == x2 && split["useSpine"] == true);
                j.set_has_front(params["covers"][0].is_string());
                j.set_has_spine(params["covers"][1].is_string());
                j.set_has_back(params["covers"][2].is_string());
                if params["switching"] != true {
                    if let Some(d) = &inbox.choice.jacket {
                        j.set_x1(d.split[0]);
                        j.set_x2(d.split[1]);
                        j.set_front(d.modes[0]);
                        j.set_spine(d.modes[1]);
                        j.set_back(d.modes[2]);
                    } else {
                        j.set_front(i32::from(!j.get_has_front()));
                        j.set_back(i32::from(!j.get_has_back()));
                        j.set_spine(i32::from(!j.get_has_spine() && split["useSpine"] == true));
                    }
                }
                let modal = app.global::<crate::AvInbox>();
                if !modal.get_selected_id().is_empty()
                    && modal.get_selected_id() == params["id"].as_str().unwrap_or_default()
                {
                    modal.set_jacket_ready(true);
                    ui.set_page("av-inbox".into());
                } else {
                    show(&ui, "av-jacket", "재킷 분할", "", vec![]);
                }
                if j.get_joined() && j.get_borrowed().size().width == 0 {
                    ui.set_notice("별도 책등 미리보기 없음".into());
                }
            },
        );
    }
}
