use std::collections::BTreeMap;

#[derive(Clone)]
pub struct Payment {
    pub label: String,
    pub detail: String,
}

// Scratch drafts and account projections are separate. Neither writes to the library.
#[derive(Default)]
pub struct Notes {
    pub quick: String,
    pub ledger: Vec<serde_json::Value>,
    pub tasks: Vec<(String, Vec<String>)>,
    pub days: BTreeMap<String, String>,
    pub payments: BTreeMap<String, Vec<Payment>>,
}

impl Notes {
    pub fn new(sample: bool) -> Self {
        let mut notes = Self::default();
        if sample {
            for date in ["2026-10-05", "2026-11-05"] {
                notes.payments.insert(
                    date.into(),
                    vec![Payment {
                        label: "이미지 서비스 구독".into(),
                        detail: "₩12,900".into(),
                    }],
                );
            }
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

#[cfg(feature = "home-account")]
pub fn account(root: &std::path::Path) -> Option<(Notes, usize)> {
    let (db, _guards) = super::library::account_connection(root)?;
    let view = app_lib::library::home::snapshot(root, &db)?;
    Some((
        Notes {
            quick: view.quick,
            days: view.days,
            ledger: view.ledger,
            tasks: view.tasks,
            ..Default::default()
        },
        view.unreadable,
    ))
}

#[cfg(not(feature = "home-account"))]
pub fn account(_: &std::path::Path) -> Option<(Notes, usize)> {
    None
}
