use super::*;
use serde_json::{json, Value};

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().filter(|id| !id.is_empty()).map(str::to_owned))
        .collect()
}
fn filter(value: &Value) -> i32 {
    value
        .as_i64()
        .filter(|id| (0..=2).contains(id))
        .unwrap_or_default() as i32
}
impl Session {
    pub(super) fn load(app: &Trial) -> Self {
        let mut state = Self::default();
        let path = app.get_pick_settings();
        if path.is_empty() {
            return state;
        }
        let path = PathBuf::from(path.as_str());
        if let Ok(bytes) = std::fs::read(&path) {
            let Ok(prefs) = serde_json::from_slice::<Value>(&bytes) else {
                return state;
            };
            state.folders = strings(&prefs["folders"]);
            state.excluded = strings(&prefs["manga"]);
            state.clips.excluded = strings(&prefs["videos"]);
            state.filters = [filter(&prefs["long"]), filter(&prefs["short"])];
            app.set_excluded_count(state.excluded.len() as i32);
            app.set_manga_source(filter(&prefs["source"]));
        }
        state.settings = Some(path);
        state
    }
    pub(super) fn save(&self, app: &Trial) {
        let Some(path) = &self.settings else { return };
        let prefs = json!({"folders":self.folders,"manga":self.excluded,"videos":self.clips.excluded,
            "source":app.get_manga_source(),"long":self.filters[0],"short":self.filters[1]});
        let save = || -> std::io::Result<()> {
            let temp = path.with_extension(format!("{}.tmp", std::process::id()));
            std::fs::create_dir_all(path.parent().unwrap())?;
            std::fs::write(&temp, prefs.to_string())?;
            std::fs::rename(&temp, path)
        };
        app.set_pick_save_failed(save().is_err());
    }
}
