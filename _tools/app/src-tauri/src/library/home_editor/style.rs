//! Keep a group dismissal atomic, using the desktop artist identity rules.
use super::MemoEditor;

impl MemoEditor {
    pub fn refresh_artist_style(&self) -> Result<bool, &'static str> {
        self.0
            .refresh_native_artist_style()
            .map_err(|_| "닮은 작가 추천 갱신 실패")
    }

    pub fn dismiss_style_group(&self, ids: &[String], artist: &str) -> Result<(), &'static str> {
        self.0
            .dismiss_artist_style_suggestion(ids, artist)
            .map_err(|_| "추천 처리 실패 · 목록 확인 필요")
    }
}
