use std::collections::BTreeMap;

#[derive(Clone)]
pub struct Payment {
    pub label: String,
    pub detail: String,
}

// The pilot has no authenticated Notes session. Keep drafts entirely in memory.
#[derive(Default)]
pub struct Notes {
    pub quick: String,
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
