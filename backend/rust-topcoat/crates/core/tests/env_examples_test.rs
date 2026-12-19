//! The UAT and PROD example files list every setting the server reads, so a
//! deploy can start from them (docs/guides/deploy.md).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use app_core::config::Config;

const EXAMPLES: [&str; 3] = [".env.example", ".env.uat.example", ".env.prod.example"];

fn read_example(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// `KEY=value` lines, set or commented out (`# KEY=value`).
fn listed_keys(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim_start_matches('#').trim();
            let (key, value) = line.split_once('=')?;
            let is_key = !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
            is_key.then(|| (key.to_owned(), value.trim().to_owned()))
        })
        .collect()
}

/// Every key `Config::from_lookup` asks for with these values.
fn keys_read(values: &BTreeMap<String, String>) -> BTreeSet<String> {
    let read = RefCell::new(BTreeSet::new());
    let _ = Config::from_lookup(|key| {
        read.borrow_mut().insert(key.to_owned());
        values.get(key).cloned()
    });
    read.into_inner()
}

/// The settings the server reads, gathered over UAT and PROD, with local and
/// S3 file storage, so keys read only in one of them are included.
fn settings_the_server_reads() -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for example in EXAMPLES {
        let base = listed_keys(&read_example(example));
        for storage in ["local", "s3"] {
            let mut values = base.clone();
            values.insert("FILES_STORAGE".into(), storage.into());
            values.insert("FILES_SIGNING_KEY".into(), "k".repeat(48));
            all.extend(keys_read(&values));
        }
    }
    all
}

#[test]
fn every_setting_is_in_every_example_file() {
    let read = settings_the_server_reads();
    assert!(
        read.contains("DATABASE_URL") && read.contains("S3_BUCKET"),
        "{read:?}"
    );
    for example in EXAMPLES {
        let text = read_example(example);
        let listed = listed_keys(&text);
        let missing: Vec<_> = read
            .iter()
            .filter(|key| !listed.contains_key(*key) && !text.contains(key.as_str()))
            .collect();
        assert!(missing.is_empty(), "{example} does not mention {missing:?}");
    }
}

#[test]
fn prod_example_names_prod_and_keeps_secrets_empty() {
    let prod = listed_keys(&read_example(".env.prod.example"));
    assert_eq!(prod["APP_ENV"], "prod");
    assert!(prod["APP_BASE_URL"].starts_with("https://"));
    assert_eq!(
        prod["FILES_SIGNING_KEY"], "",
        "never ship a signing key in an example"
    );
    assert_eq!(
        listed_keys(&read_example(".env.uat.example"))["APP_ENV"],
        "uat"
    );
}
