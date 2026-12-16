//! Keep a group dismissal atomic, using the desktop artist identity rules.
use super::MemoEditor;

impl MemoEditor {
    pub fn dismiss_style_group(&self, ids: &[String], artist: &str) -> Result<(), &'static str> {
        self.0
            .dismiss_artist_style_suggestion(ids, artist)
            .map_err(|_| "추천을 처리하지 못했어요. 목록을 다시 확인해 주세요.")
    }
}
