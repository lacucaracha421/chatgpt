use std::collections::BTreeMap;

#[derive(Clone)]
pub struct Payment {
    pub label: String,
    pub detail: String,
}

// Never share scratch drafts with an account session.
#[derive(Default)]
pub struct Notes {
    pub quick: String,
    pub ledger: Vec<serde_json::Value>,
    pub board: Vec<serde_json::Value>,
    pub concealed: Vec<serde_json::Value>,
    pub tasks: Vec<(String, Vec<String>)>,
    pub days: BTreeMap<String, String>,
    pub payments: BTreeMap<String, Vec<Payment>>,
}

impl Notes {
    pub fn new(sample: bool) -> Self {
        let mut notes = Self::default();
        if sample {
            use serde_json::json;
            notes.ledger = vec![
                json!({"type":"ledger","id":"fixture","income":1200000,
                    "recurring":[{"id":"art","name":"이미지 서비스 구독","start":"2026-10-05",
                        "amount":12900,"unit":"month","every":1}]}),
                json!({"type":"ledger","id":"second","createdAt":"2026-10-01",
                    "recurring":[{"id":"trial","name":"음악 구독","trial":true,"start":"2026-10-05",
                        "amount":8500,"unit":"month","every":1}]}),
                json!({"type":"ledger-month","ledger":"fixture","month":"2026-10",
                    "entries":[{"id":"book","name":"단행본","date":"2026-10-31","amount":7800},
                               {"id":"pay","name":"원고료","date":"2026-10-31","amount":45000,"in":true}]}),
            ];
        }
        notes
    }

    pub fn edit(&mut self, key: &str, value: String) {
        if key.is_empty() {
            self.quick = value;
        } else if value.is_empty() {
            self.days.remove(key);
        } else {
            self.days.insert(key.into(), value);
        }
    }
}

impl Notes {
    pub fn value(&self, key: &str) -> &str {
        if key.is_empty() {
            &self.quick
        } else {
            self.days.get(key).map_or("", String::as_str)
        }
    }
}

pub struct Account {
    pub notes: Notes,
    pub unreadable: usize,
    pub editor: Option<std::sync::Arc<Editor>>,
    pub origin: Option<String>,
}

pub struct Editor {
    // On Windows the last writer tries to remove the guarded WAL files on close,
    // blocking folder reads during deletion retries. Keep the validated reader
    // idle (no transaction) until the editor is dropped. The mutex makes it Sync.
    #[cfg(all(feature = "home-account", windows))]
    _reader: std::sync::Mutex<rusqlite::Connection>,
    #[cfg(feature = "home-account")]
    _guards: Vec<std::fs::File>,
    #[cfg(feature = "home-account")]
    pub(crate) inner: app_lib::library::MemoEditor,
    #[cfg(feature = "home-account")]
    pub(crate) reviews: crate::organizer::ReviewCache,
}

impl Editor {
    #[cfg(feature = "home-account")]
    pub(crate) fn for_assets(root: &std::path::Path) -> Option<Self> {
        let (db, guards) = super::library::editor_connection(root)?;
        Self::from_reader(root, db, guards)
    }

    #[cfg(feature = "home-account")]
    fn from_reader(
        root: &std::path::Path,
        db: rusqlite::Connection,
        guards: Vec<std::fs::File>,
    ) -> Option<Self> {
        let inner = app_lib::library::MemoEditor::open(root, &db)?;
        debug_assert!(db.is_autocommit());
        Some(Self {
            inner,
            reviews: Default::default(),
            #[cfg(windows)]
            _reader: std::sync::Mutex::new(db),
            _guards: guards,
        })
    }

    pub fn save(&self, date: &str, expected: &str, value: &str) -> Result<(), &'static str> {
        #[cfg(feature = "home-account")]
        {
            use app_lib::library::home::MemoError;
            self.inner
                .save(date, expected, value)
                .map_err(|error| match error {
                    MemoError::Changed => "다른 기기의 변경 사항과 충돌",
                    MemoError::TooLong => "메모 길이 초과",
                    MemoError::Unavailable => "메모 저장 실패",
                })
        }
        #[cfg(not(feature = "home-account"))]
        {
            let _ = (date, expected, value);
            Err("편집 불가")
        }
    }

    pub fn sync(&self, origin: &str) -> Option<bool> {
        #[cfg(feature = "home-account")]
        {
            self.inner.sync(origin)
        }
        #[cfg(not(feature = "home-account"))]
        {
            let _ = origin;
            None
        }
    }
}

#[cfg(feature = "home-account")]
pub fn account(
    root: &std::path::Path,
    edit: bool,
    writer: Option<std::sync::Arc<Editor>>,
) -> Option<Account> {
    let (db, guards) = if edit && writer.is_none() {
        super::library::editor_connection(root)?
    } else {
        super::library::account_connection(root)?
    };
    let view = app_lib::library::home::snapshot(root, &db)?;
    let origin = edit
        .then(|| app_lib::library::home::album_origin(&db))
        .flatten();
    let editor = if edit {
        writer.or_else(|| Editor::from_reader(root, db, guards).map(std::sync::Arc::new))
    } else {
        None
    };
    Some(Account {
        unreadable: view.unreadable,
        notes: view.into(),
        editor,
        origin,
    })
}

#[cfg(not(feature = "home-account"))]
pub fn account(_: &std::path::Path, _: bool, _: Option<std::sync::Arc<Editor>>) -> Option<Account> {
    None
}

#[cfg(feature = "home-account")]
impl From<app_lib::library::home::Snapshot> for Notes {
    fn from(view: app_lib::library::home::Snapshot) -> Self {
        Self {
            quick: view.quick,
            days: view.days,
            ledger: view.ledger,
            board: view.board,
            concealed: view.concealed,
            tasks: view.tasks,
            ..Default::default()
        }
    }
}
