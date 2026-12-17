//! The native viewer uses the same account projection and write gates as the desktop commands.
use super::MemoEditor;
use crate::library::{
    credential, error::LibraryError, server_release_calendar::ServerCalendarRun,
    server_release_checks::ServerReleaseCheck,
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, thread, time::Duration};

impl MemoEditor {
    pub fn pc_release_cover(provider: &str, key: &str) -> Option<Vec<u8>> {
        crate::media_protocol::release_cover(provider, key)
    }

    pub fn pc_release_snapshot(&self, books: bool) -> Result<Value, LibraryError> {
        if books {
            let names = {
                let db = self.0.connection()?;
                let mut stmt = db.prepare("SELECT id, name FROM collections WHERE type='manga' AND legacy_kind IS NOT 'gacha'")?;
                let rows =
                    stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
                rows.collect::<Result<BTreeMap<_, _>, _>>()?
            };
            return Ok(json!({"names":names, "board":self.0.list_release_board()?,
                "inbox": self.0.list_release_inbox()?}));
        }
        Ok(
            json!({"calendar": self.0.release_calendar()?, "wishlist": self.0.list_release_watch()?}),
        )
    }

    pub fn pc_release_interest(&self, id: &str, add: bool) -> Result<(), LibraryError> {
        if add {
            self.0.add_release_watch(id)?;
        } else {
            self.0.remove_release_watch(id)?;
        }
        if self.0.server_release_wishlist_blocked()? {
            self.0.flush_release_wishlist_edits()?;
        }
        Ok(())
    }

    pub fn pc_release_read(
        &self,
        books: bool,
        events: BTreeMap<String, Vec<String>>,
    ) -> Result<(), LibraryError> {
        if books {
            for (id, ids) in events {
                for chunk in ids.chunks(2000) {
                    self.0.acknowledge_release_events(&id, chunk.to_vec())?;
                }
            }
        } else {
            self.0.acknowledge_release_watch_events(
                &events.into_values().flatten().collect::<Vec<_>>(),
            )?;
            if self.0.server_release_wishlist_blocked()? {
                self.0.flush_release_wishlist_edits()?;
            }
        }
        Ok(())
    }

    pub fn pc_refresh_calendar(
        &self,
        manual: bool,
        current: impl Fn() -> bool,
    ) -> Result<&'static str, LibraryError> {
        if self.0.server_release_calendar_enabled() {
            if manual {
                match self.0.request_server_release_calendar()? {
                    ServerCalendarRun::RateLimited { .. } => {
                        return Ok("잠시 후 다시 새로고침해 주세요.")
                    }
                    ServerCalendarRun::Unavailable => {
                        return Ok("서버에서 발매 일정을 확인할 수 없어요.")
                    }
                    ServerCalendarRun::Local => {
                        self.0.refresh_release_calendar(true)?;
                        return Ok("");
                    }
                    ServerCalendarRun::Queued => {
                        for i in 0..6 {
                            if !current() {
                                return Ok("");
                            }
                            thread::sleep(Duration::from_secs(1));
                            let status = self.0.server_release_calendar_status()?;
                            if i > 0 && status["busy"] != true {
                                break;
                            }
                        }
                    }
                }
            }
            if current() {
                self.0.refresh_server_calendar_cache(manual)?;
            }
        } else if manual || self.0.release_calendar()?.sources.iter().any(|s| s.due) {
            self.0.refresh_release_calendar(manual)?;
        }
        if current() {
            self.0.refresh_release_wishlist()?;
        }
        Ok("")
    }

    pub fn pc_refresh_books(
        &self,
        japan: bool,
        current: impl Fn() -> bool,
    ) -> Result<String, LibraryError> {
        let provider = if japan { "mangadex" } else { "kakao" };
        let server = self.0.server_release_checks_enabled(provider);
        if server {
            match self.0.request_server_release_check(provider)? {
                ServerReleaseCheck::RateLimited { .. } => {
                    return Ok("잠시 후 다시 확인해 주세요.".into())
                }
                ServerReleaseCheck::Local => return Ok("서버 신간 확인을 시작할 수 없어요.".into()),
                ServerReleaseCheck::Started { .. } => {}
            }
        }
        let mut checks = 0;
        for round in 0.. {
            if !current() {
                break;
            }
            let status = if server {
                thread::sleep(Duration::from_secs(1));
                self.0.collection_update_status(provider)?
            } else {
                let key = if japan {
                    Ok(String::new())
                } else {
                    credential::read_kakao_key()
                };
                self.0.run_collection_updates(provider, key)?
            };
            if server {
                checks = status.checked;
            } else {
                checks += status.checked;
            }
            if status.retry_at.is_some() || status.stop_reason.is_some() || status.failed > 0 {
                return Ok(format!(
                    "확인 {checks}개 · 실패 {}개 · 남음 {}개",
                    status.failed, status.remaining
                ));
            }
            if server {
                if round >= 7 || (round > 0 && !status.busy) {
                    break;
                }
            } else if status.remaining == 0 || status.busy || status.checked == 0 {
                break;
            } else {
                thread::sleep(Duration::from_secs(1));
            }
        }
        Ok(format!("신간 확인 {checks}개"))
    }
}
