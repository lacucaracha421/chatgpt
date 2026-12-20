//! Preserve the provider strings for storage. Only filter and translate what the user sees.
use regex::RegexSet;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

#[derive(Deserialize)]
struct Catalog {
    names: HashMap<String, String>,
    hidden: Vec<Filter>,
}
#[derive(Deserialize)]
struct Filter {
    pattern: String,
    flags: String,
}

fn normalized(input: &str) -> String {
    icu_normalizer::ComposingNormalizer::new_nfkc()
        .normalize(input)
        .trim()
        .to_owned()
}

static RULES: LazyLock<(HashMap<String, String>, RegexSet)> = LazyLock::new(|| {
    let catalog: Catalog = serde_json::from_str(include_str!(
        "../../../../../../src/collections/avGenreCatalog.json"
    ))
    .expect("bundled AV genre catalog");
    let names = catalog
        .names
        .into_iter()
        .map(|(k, v)| (normalized(&k).to_lowercase(), v))
        .collect();
    let hidden = RegexSet::new(catalog.hidden.into_iter().map(|rule| {
        if rule.flags == "i" {
            format!("(?i){}", rule.pattern)
        } else {
            rule.pattern
        }
    }))
    .expect("bundled AV genre filters");
    (names, hidden)
});

pub(super) fn display(tags: &[String]) -> Value {
    let (names, hidden) = &*RULES;
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for tag in tags {
        if tag.trim().is_empty() || !seen.insert(tag) {
            continue;
        }
        let key = normalized(tag);
        if hidden.is_match(&key) || hidden.is_match(tag.trim()) {
            continue;
        }
        let name = names
            .get(&key.to_lowercase())
            .map_or(tag.trim(), String::as_str);
        rows.push(json!({"original":tag, "name":name}));
    }
    Value::Array(rows)
}
