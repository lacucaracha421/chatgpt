//! The standalone gallery's generated-data workspace. It accepts no path,
//! never uses OS credentials and cannot sync. Exercise the real encrypted
//! note store and the same mutation validation as the interactive editor.
use super::{home, Library};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{json, Value};
use zeroize::Zeroizing;

pub struct DemoNotes {
    lib: Library,
    key: Zeroizing<[u8; 32]>,
    _directory: tempfile::TempDir,
}

impl DemoNotes {
    pub fn new() -> Option<Self> {
        let directory = tempfile::tempdir().ok()?;
        let lib = Library::open(directory.path()).ok()?;
        let mut key = Zeroizing::new([0; 32]);
        SystemRandom::new().fill(&mut *key).ok()?;
        let demo = Self {
            lib,
            key,
            _directory: directory,
        };
        for (title, body, pinned) in [
            ("이번 달에 읽을 책", "단행본 2권\n신간 목록 확인", true),
            ("전시 일정", "토요일 오후 2시", false),
        ] {
            demo.apply(json!({"op":"note","id":"","revision":0,"type":"text","title":title,"body":body,"pinned":pinned})).ok()?;
        }
        let id = demo
            .apply(json!({"op":"note","id":"","revision":0,"type":"ledger","title":"구독"}))
            .ok()?;
        demo.apply(json!({"op":"subscription","id":id,"revision":1,
            "recurring":{"id":"","name":"이미지 서비스 구독","amount":12900,"unit":"month","every":1,"start":"2026-10-05"}})).ok()?;
        for (date, name, amount, incoming) in [
            ("2026-10-31", "단행본", 7800, false),
            ("2026-10-31", "원고료", 45000, true),
        ] {
            demo.apply(
                json!({"op":"entry","id":id,"revision":2,"monthId":"","monthRevision":0,
                "entry":{"id":"","name":name,"date":date,"amount":amount,"in":incoming}}),
            )
            .ok()?;
        }
        Some(demo)
    }

    pub fn apply(&self, command: Value) -> Result<String, home::MemoError> {
        home::board_apply_with_key(&self.lib, &self.key[..], command)
    }

    pub fn snapshot(&self) -> Option<home::Snapshot> {
        let db = self.lib.connection().ok()?;
        home::project(&db, &self.key[..]).ok()
    }
}
