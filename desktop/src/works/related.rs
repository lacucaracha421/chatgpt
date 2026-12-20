//! AV detail links are read on demand, independently of active shelf filters.
use super::*;
use crate::{Av, AvRow};
use serde_json::Value;

pub(super) fn clear(av: &Av) {
    av.set_related_open(false);
    av.set_related_ready(false);
    av.set_related_loading(false);
    av.set_work_links(Default::default());
    av.set_copied(false);
}

fn current(app: &Trial) -> Option<String> {
    let av = app.global::<Av>();
    (app.get_work_dialog()
        && app.get_works_open()
        && app.get_work_category() == 4
        && !app.get_safe_only()
        && !app.get_private_mode()
        && !av.get_shown()
        && !av.get_work().is_empty()
        && app.get_work_info().id == av.get_work())
    .then(|| av.get_work().to_string())
}

fn entries(v: &Value, current: &str) -> Vec<AvRow> {
    let mut rows = Vec::new();
    let mut group = |title: String, items: &Value| {
        let Some(list) = items.as_array().filter(|items| !items.is_empty()) else {
            return;
        };
        rows.push(AvRow {
            title: title.into(),
            ..Default::default()
        });
        for item in list {
            let Some(id) = item["collectionId"].as_str() else {
                continue;
            };
            let code = item["productCode"].as_str().filter(|s| !s.is_empty());
            rows.push(AvRow {
                title: code
                    .or_else(|| item["name"].as_str())
                    .unwrap_or_default()
                    .into(),
                sub: item["releaseDate"].as_str().unwrap_or_default().into(),
                id: id.into(),
                marked: id == current,
                ..Default::default()
            });
        }
    };
    for (key, label) in [("series", "같은 시리즈"), ("label", "같은 레이블")] {
        if let Some(name) = v[key]["name"].as_str() {
            group(format!("{label}  ·  {name}"), &v[key]["items"]);
        }
    }
    for p in v["performers"].as_array().into_iter().flatten() {
        #[cfg(feature = "home-account")]
        let name = crate::performers::display(p).0;
        #[cfg(not(feature = "home-account"))]
        let name = p["displayName"].as_str().unwrap_or_default();
        group(format!("{name}  ·  다른 작품"), &p["items"]);
    }
    rows
}

fn read(root: Option<&Path>, id: &str) -> Result<Value, String> {
    #[cfg(feature = "home-account")]
    if let Some(path) = root {
        return works::related(path, id);
    }
    let _ = (root, id);
    Ok(Value::Null)
}

pub(super) fn attach(app: &Trial, state: Rc<RefCell<State>>, root: Option<PathBuf>) {
    let av = app.global::<Av>();
    let weak = app.as_weak();
    av.on_copy_code(move || {
        let app = weak.unwrap();
        if current(&app).is_none() {
            return;
        }
        let code = app
            .get_work_info()
            .facts
            .iter()
            .find(|f| f.label == "품번")
            .map(|f| f.value);
        if let Some(value) = code.filter(|s| !s.is_empty()) {
            app.global::<Av>()
                .set_copied(app.global::<crate::AssetActions>().invoke_copy(value));
        }
    });
    let weak = app.as_weak();
    let source = state.clone();
    av.on_load_links(move || {
        let app = weak.unwrap();
        let Some(id) = current(&app) else { return };
        let av = app.global::<Av>();
        if av.get_related_ready() || av.get_related_loading() {
            return;
        }
        av.set_related_loading(true);
        let cancel = source.borrow().detail.clone();
        let root = root.clone();
        let target = id.clone();
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = send.send(read(root.as_deref(), &target));
        });
        let weak = app.as_weak();
        slint::spawn_local(async move {
            let result = receive.await;
            let Some(app) = weak.upgrade() else { return };
            if cancel.load(Ordering::Relaxed) || app.global::<Av>().get_work() != id.as_str() {
                return;
            }
            let av = app.global::<Av>();
            av.set_related_loading(false);
            if app.get_private_mode() || app.get_safe_only() {
                return;
            }
            if let Ok(Ok(v)) = result {
                av.set_work_links(ModelRc::new(VecModel::from(entries(&v, &id))));
                av.set_related_ready(true);
            }
        })
        .unwrap();
    });
    let weak = app.as_weak();
    let source = state.clone();
    av.on_jump_work(move |target| {
        let app = weak.unwrap();
        let Some(id) = current(&app) else { return };
        if target.is_empty()
            || target == id.as_str()
            || !app
                .global::<Av>()
                .get_work_links()
                .iter()
                .any(|item| item.id == target)
        {
            return;
        }
        let mut data = source.borrow_mut();
        if !data
            .works
            .iter()
            .any(|w| w.kind == "AV" && w.id == target.as_str())
        {
            return;
        }
        if let Some(pos) = data.linked_from.iter().position(|v| v == target.as_str()) {
            data.linked_from.truncate(pos);
        } else {
            data.linked_from.push(id);
        }
        drop(data);
        app.invoke_show_work(-1, target);
    });
    let weak = app.as_weak();
    av.on_return_work(move || {
        let app = weak.unwrap();
        if current(&app).is_none() {
            return false;
        }
        let mut data = state.borrow_mut();
        let Some(previous) = data.linked_from.pop() else {
            return false;
        };
        let Some(idx) = data
            .works
            .iter()
            .position(|w| w.kind == "AV" && w.id == previous)
        else {
            return false;
        };
        let index = data
            .filtered
            .iter()
            .position(|&i| i == idx)
            .map_or(-1, |i| i as i32);
        drop(data);
        app.invoke_show_work(index, previous.into());
        true
    });
}
