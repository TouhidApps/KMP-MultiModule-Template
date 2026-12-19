//! `openapi.json` covers every API route and matches the code
//! (docs/guides/openapi.md).

mod common;

use std::collections::BTreeSet;

use app_web::openapi::{document, operations};
use common::TestApp;
use serde_json::Value;
use topcoat::router::Methods;

/// The routes the spec must describe: the JSON API and `/health`.
fn is_documented_route(path: &str) -> bool {
    path.starts_with("/api/") || path == "/health"
}

fn spec_file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../openapi.json")
}

#[tokio::test]
async fn every_api_route_is_in_the_spec_and_nothing_else() {
    let app = TestApp::new().await;
    let mut served = BTreeSet::new();
    for route in app.router.routes() {
        let path = route.path().as_str();
        if !is_documented_route(path) {
            continue;
        }
        match route.methods() {
            Methods::Only(methods) => {
                for method in methods {
                    served.insert(format!("{method} {path}"));
                }
            }
            Methods::Any => panic!("{path} accepts any method: give it one"),
        }
    }
    let documented: BTreeSet<String> = operations()
        .iter()
        .map(|operation| format!("{} {}", operation.method, operation.path))
        .collect();

    let missing: Vec<_> = served.difference(&documented).collect();
    let unknown: Vec<_> = documented.difference(&served).collect();
    assert!(
        missing.is_empty(),
        "routes missing from openapi.json; describe them in their module's api_doc(): {missing:#?}"
    );
    assert!(
        unknown.is_empty(),
        "documented routes that don't exist: {unknown:#?}"
    );
    assert_eq!(
        documented.len(),
        operations().len(),
        "a route is documented twice"
    );
}

#[test]
fn every_path_parameter_is_described() {
    for operation in operations() {
        let mut names = operation.path_names();
        let mut described = operation.documented_path_params();
        names.sort_unstable();
        described.sort_unstable();
        assert_eq!(names, described, "{} {}", operation.method, operation.path);
    }
}

#[test]
fn every_reference_points_at_a_schema_with_its_own_name() {
    let spec = document();
    let schemas = spec["components"]["schemas"].as_object().unwrap();
    for name in schemas.keys() {
        assert!(
            !name.ends_with(|c: char| c.is_ascii_digit()),
            "`{name}`: two types share a name; rename one with #[schemars(rename = \"...\")]"
        );
    }
    let mut refs = Vec::new();
    collect_refs(&spec, &mut refs);
    assert_ne!(refs.len(), 0, "the document has no $ref");
    for reference in refs {
        let name = reference
            .strip_prefix("#/components/schemas/")
            .unwrap_or_else(|| panic!("unexpected $ref {reference}"));
        assert!(
            schemas.contains_key(name),
            "$ref to a missing schema: {reference}"
        );
    }
}

#[test]
fn openapi_json_matches_the_code() {
    let generated = serde_json::to_string_pretty(&document()).unwrap() + "\n";
    if std::env::var_os("UPDATE_OPENAPI").is_some() {
        std::fs::write(spec_file(), &generated).unwrap();
        return;
    }
    let saved = std::fs::read_to_string(spec_file()).unwrap_or_default();
    assert!(
        saved == generated,
        "openapi.json is out of date: run `UPDATE_OPENAPI=1 cargo test -p app-web --test openapi_test` and commit it"
    );
}

fn collect_refs(value: &Value, refs: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                if key == "$ref" {
                    refs.push(value.as_str().unwrap().to_owned());
                } else {
                    collect_refs(value, refs);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect_refs(item, refs)),
        _ => {}
    }
}
