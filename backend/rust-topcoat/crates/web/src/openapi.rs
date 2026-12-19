//! The JSON API's `OpenAPI` 3.1 document, kept in `openapi.json` at the root of
//! this backend. Guide: `docs/guides/openapi.md`.
//!
//! Each API module describes its own routes in an `api_doc()` function next
//! to its handlers, with the request and response types it really uses
//! (`#[derive(JsonSchema)]`), so the schemas follow serde's renames. This
//! module puts them together. `tests/openapi_test.rs` fails when a route is
//! missing here, or when `openapi.json` is out of date
//! (`UPDATE_OPENAPI=1 cargo test -p app-web --test openapi_test` rewrites it).

use schemars::{JsonSchema, Schema, SchemaGenerator, generate::SchemaSettings};
use serde_json::{Map, Value, json};

use crate::{
    app::{api::v1, health},
    demo,
    http::ErrorBody,
};

/// Every documented operation, in the order of the document's tags.
#[must_use]
pub fn operations() -> Vec<Operation> {
    [
        health::api_doc(),
        v1::app::config::api_doc(),
        v1::app::status::api_doc(),
        v1::auth::api_doc(),
        v1::me::api_doc(),
        v1::devices::api_doc(),
        v1::push::inbox::api_doc(),
        v1::push::events::api_doc(),
        v1::notices::api_doc(),
        v1::banners::api_doc(),
        v1::banners::banner_id::api_doc(),
        v1::faqs::api_doc(),
        v1::feedback::api_doc(),
        v1::pages::slug::api_doc(),
        v1::legal::doc_type::api_doc(),
        v1::legal::status::api_doc(),
        v1::legal::acceptances::api_doc(),
        v1::app_errors::api_doc(),
        v1::app_events::api_doc(),
        demo::api_doc(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The tags, in the order the document lists them.
const TAGS: [(&str, &str); 11] = [
    ("system", "The server itself"),
    ("app", "Remote config and app status, read on every start"),
    ("auth", "App users sign in"),
    ("me", "The signed-in user's account"),
    ("devices", "Device check-in and push"),
    ("content", "Notices, banners, FAQs and pages"),
    ("feedback", "Feedback from the app"),
    ("legal", "Privacy policy and terms"),
    ("telemetry", "Error reports and analytics events"),
    ("push", "The notification inbox"),
    ("demo", "Sample data for the app's Flowers demo"),
];

/// The whole document.
#[must_use]
pub fn document() -> Value {
    let mut requests = SchemaGenerator::new(settings().for_deserialize());
    let mut responses = SchemaGenerator::new(settings().for_serialize());
    let error = responses.subschema_for::<ErrorBody>();
    let error_envelope = json!({ "$ref": "#/components/schemas/ErrorEnvelope" });

    let mut paths = Map::new();
    for operation in operations() {
        let value = operation.to_json(&mut requests, &mut responses, &error_envelope);
        let item = paths
            .entry(operation.path)
            .or_insert_with(|| Value::Object(Map::new()));
        item[operation.method.to_lowercase()] = value;
    }

    let mut schemas = responses.take_definitions(true);
    schemas.insert(
        "ErrorEnvelope".into(),
        json!({
            "description": "Every error answer.",
            "type": "object",
            "required": ["error"],
            "properties": { "data": { "type": "null" }, "error": error }
        }),
    );
    for (name, schema) in requests.take_definitions(true) {
        assert!(
            schemas.insert(name.clone(), schema).is_none(),
            "two types are both named `{name}` in openapi.json: rename one with #[schemars(rename = \"...\")]"
        );
    }

    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "KMP.BD API",
            "version": "1",
            "description": "The JSON API of the KMP app. Every answer is the envelope \
                `{\"data\": …, \"error\": null}` or `{\"data\": null, \"error\": {\"code\", \"message\", \"fields\"?}}`; \
                `error.code` is stable, `message` is for logs. Any call can answer `429 rate_limited` \
                with `Retry-After`. Generated from the code: docs/guides/openapi.md."
        },
        "servers": [
            { "url": "http://localhost:3000", "description": "Docker Compose (UAT)" }
        ],
        "tags": TAGS.iter().map(|(name, description)| json!({"name": name, "description": description})).collect::<Vec<_>>(),
        "paths": paths,
        "components": {
            "schemas": schemas,
            "securitySchemes": {
                "bearer": {
                    "type": "http",
                    "scheme": "bearer",
                    "description": "The access token from `/api/v1/auth/*`. Expired: `401`, refresh at `/api/v1/auth/refresh` and retry once."
                }
            }
        }
    })
}

/// JSON Schema 2020-12 (the dialect of `OpenAPI` 3.1), with the types under
/// `components/schemas`.
fn settings() -> SchemaSettings {
    let mut settings = SchemaSettings::draft2020_12();
    settings.definitions_path = "/components/schemas".into();
    settings.meta_schema = None;
    settings
}

fn schema_of<T: JsonSchema>(generator: &mut SchemaGenerator) -> Schema {
    generator.subschema_for::<T>()
}

type SchemaFn = fn(&mut SchemaGenerator) -> Schema;

/// Who may call an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auth {
    /// No sign-in.
    Public,
    /// `Authorization: Bearer …` is needed.
    Bearer,
    /// Works signed out; with a token it acts for that user.
    OptionalBearer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Location {
    Path,
    Query,
    Header,
}

#[derive(Debug, Clone)]
struct Param {
    name: &'static str,
    location: Location,
    description: &'static str,
    required: bool,
    kind: &'static str,
}

/// A part of a `multipart/form-data` body.
#[derive(Debug, Clone, Copy)]
pub struct Part {
    pub name: &'static str,
    pub description: &'static str,
    pub file: bool,
    pub required: bool,
}

#[derive(Debug, Clone)]
enum Body {
    Json(SchemaFn),
    Multipart(&'static [Part]),
}

#[derive(Debug, Clone)]
enum Success {
    Json(u16, SchemaFn),
    /// Not in the envelope (`/health`).
    Raw(u16, SchemaFn),
    Empty(u16),
}

/// One route of the API, as `openapi.json` describes it.
#[derive(Debug, Clone)]
pub struct Operation {
    pub method: &'static str,
    pub path: &'static str,
    tag: &'static str,
    summary: &'static str,
    description: Option<&'static str>,
    auth: Auth,
    params: Vec<Param>,
    body: Option<Body>,
    success: Option<Success>,
    errors: Vec<(u16, &'static str)>,
    etag: bool,
}

impl Operation {
    fn new(
        method: &'static str,
        path: &'static str,
        tag: &'static str,
        summary: &'static str,
    ) -> Self {
        Self {
            method,
            path,
            tag,
            summary,
            description: None,
            auth: Auth::Public,
            params: Vec::new(),
            body: None,
            success: None,
            errors: Vec::new(),
            etag: false,
        }
    }

    #[must_use]
    pub fn get(path: &'static str, tag: &'static str, summary: &'static str) -> Self {
        Self::new("GET", path, tag, summary)
    }

    #[must_use]
    pub fn post(path: &'static str, tag: &'static str, summary: &'static str) -> Self {
        Self::new("POST", path, tag, summary)
    }

    /// Longer Markdown text under the summary.
    #[must_use]
    pub fn describe(mut self, description: &'static str) -> Self {
        self.description = Some(description);
        self
    }

    #[must_use]
    pub fn auth(mut self, auth: Auth) -> Self {
        self.auth = auth;
        self
    }

    fn param(mut self, param: Param) -> Self {
        self.params.push(param);
        self
    }

    /// A `{name}` segment of the path.
    #[must_use]
    pub fn path_param(self, name: &'static str, description: &'static str) -> Self {
        self.param(Param {
            name,
            location: Location::Path,
            description,
            required: true,
            kind: "string",
        })
    }

    #[must_use]
    pub fn query(self, name: &'static str, description: &'static str) -> Self {
        self.param(Param {
            name,
            location: Location::Query,
            description,
            required: false,
            kind: "string",
        })
    }

    #[must_use]
    pub fn required_query(
        self,
        name: &'static str,
        kind: &'static str,
        description: &'static str,
    ) -> Self {
        self.param(Param {
            name,
            location: Location::Query,
            description,
            required: true,
            kind,
        })
    }

    /// `X-Installation-Id`: the install, as sent to `POST /api/v1/devices`.
    #[must_use]
    pub fn installation_id(self, description: &'static str) -> Self {
        self.param(Param {
            name: "X-Installation-Id",
            location: Location::Header,
            description,
            required: false,
            kind: "uuid",
        })
    }

    /// The `?locale=` most content reads take.
    #[must_use]
    pub fn locale(self) -> Self {
        self.query(
            "locale",
            "The app's language (`en`, `bn`); without it, `Accept-Language` decides.",
        )
    }

    /// `ETag` on the answer; `If-None-Match` with it gives `304` and no body.
    #[must_use]
    pub fn etag(mut self) -> Self {
        self.etag = true;
        self
    }

    #[must_use]
    pub fn json_body<T: JsonSchema>(mut self) -> Self {
        self.body = Some(Body::Json(schema_of::<T>));
        self
    }

    #[must_use]
    pub fn multipart(mut self, parts: &'static [Part]) -> Self {
        self.body = Some(Body::Multipart(parts));
        self
    }

    /// The answer's `data` on success.
    #[must_use]
    pub fn answers<T: JsonSchema>(mut self, status: u16) -> Self {
        self.success = Some(Success::Json(status, schema_of::<T>));
        self
    }

    /// An answer outside the `{data, error}` envelope, under these statuses.
    #[must_use]
    pub fn answers_raw<T: JsonSchema>(mut self, status: u16) -> Self {
        self.success = Some(Success::Raw(status, schema_of::<T>));
        self
    }

    /// Success with no body, e.g. `204`.
    #[must_use]
    pub fn answers_empty(mut self, status: u16) -> Self {
        self.success = Some(Success::Empty(status));
        self
    }

    /// An error this route answers, beyond the ones every route can give.
    #[must_use]
    pub fn error(mut self, status: u16, description: &'static str) -> Self {
        self.errors.push((status, description));
        self
    }

    /// The `{name}`s in the path.
    #[must_use]
    pub fn path_names(&self) -> Vec<&'static str> {
        self.path
            .split('/')
            .filter_map(|segment| segment.strip_prefix('{')?.strip_suffix('}'))
            .collect()
    }

    /// The path parameters this operation documents.
    #[must_use]
    pub fn documented_path_params(&self) -> Vec<&'static str> {
        self.params
            .iter()
            .filter(|param| param.location == Location::Path)
            .map(|param| param.name)
            .collect()
    }

    fn to_json(
        &self,
        requests: &mut SchemaGenerator,
        responses: &mut SchemaGenerator,
        error: &Value,
    ) -> Value {
        let mut operation = json!({
            "tags": [self.tag],
            "summary": self.summary,
            "operationId": operation_id(self.method, self.path),
        });
        if let Some(description) = self.description {
            operation["description"] = json!(description);
        }
        match self.auth {
            Auth::Public => {}
            Auth::Bearer => operation["security"] = json!([{ "bearer": [] }]),
            Auth::OptionalBearer => operation["security"] = json!([{}, { "bearer": [] }]),
        }

        let mut params: Vec<Value> = self.params.iter().map(param_json).collect();
        if self.etag {
            params.push(json!({
                "name": "If-None-Match",
                "in": "header",
                "description": "The `ETag` of the copy the app has; unchanged gives `304`.",
                "schema": { "type": "string" }
            }));
        }
        if !params.is_empty() {
            operation["parameters"] = Value::Array(params);
        }

        match &self.body {
            Some(Body::Json(schema)) => {
                operation["requestBody"] = json!({
                    "required": true,
                    "content": { "application/json": { "schema": schema(requests) } }
                });
            }
            Some(Body::Multipart(parts)) => {
                operation["requestBody"] = json!({
                    "required": true,
                    "content": { "multipart/form-data": { "schema": multipart_schema(parts) } }
                });
            }
            None => {}
        }

        operation["responses"] = self.responses_json(responses, error);
        operation
    }

    fn responses_json(&self, responses: &mut SchemaGenerator, error: &Value) -> Value {
        let mut answers = Map::new();
        match &self.success {
            Some(Success::Json(status, schema)) => {
                answers.insert(
                    status.to_string(),
                    json!({
                        "description": "Success",
                        "content": { "application/json": { "schema": {
                            "type": "object",
                            "required": ["data"],
                            "properties": { "data": schema(responses), "error": { "type": "null" } }
                        } } }
                    }),
                );
            }
            Some(Success::Raw(status, schema)) => {
                answers.insert(
                    status.to_string(),
                    json!({
                        "description": "Success",
                        "content": { "application/json": { "schema": schema(responses) } }
                    }),
                );
            }
            Some(Success::Empty(status)) => {
                answers.insert(
                    status.to_string(),
                    json!({ "description": "Success, no body" }),
                );
            }
            None => {}
        }
        if self.etag {
            answers.insert(
                "304".into(),
                json!({ "description": "Not modified: the app's copy is current" }),
            );
        }

        let mut errors = self.errors.clone();
        if self.body.is_some() {
            errors.push((400, "`bad_request`: the body could not be read"));
            errors.push((422, "`validation_error`: `error.fields` names the fields"));
        }
        if self.auth != Auth::Public {
            errors.push((401, "`invalid_access_token` or `unauthorized`: no valid access token; refresh it and retry once"));
        }
        if self.path.starts_with("/api/") {
            errors.push((429, "`rate_limited`: wait for the seconds in `Retry-After`"));
        }
        errors.sort_by_key(|(status, _)| *status);
        let mut by_status: Vec<(u16, Vec<&str>)> = Vec::new();
        for (status, description) in errors {
            match by_status.last_mut() {
                Some((last, descriptions)) if *last == status => descriptions.push(description),
                _ => by_status.push((status, vec![description])),
            }
        }
        for (status, descriptions) in by_status {
            answers.insert(
                status.to_string(),
                json!({
                    "description": descriptions.join("; "),
                    "content": { "application/json": { "schema": error } }
                }),
            );
        }
        Value::Object(answers)
    }
}

fn param_json(param: &Param) -> Value {
    let location = match param.location {
        Location::Path => "path",
        Location::Query => "query",
        Location::Header => "header",
    };
    let schema = match param.kind {
        "uuid" => json!({ "type": "string", "format": "uuid" }),
        "integer" => json!({ "type": "integer", "minimum": 0 }),
        _ => json!({ "type": "string" }),
    };
    json!({
        "name": param.name,
        "in": location,
        "required": param.required,
        "description": param.description,
        "schema": schema
    })
}

fn multipart_schema(parts: &[Part]) -> Value {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for part in parts {
        let schema = if part.file {
            json!({ "type": "string", "contentMediaType": "application/octet-stream", "description": part.description })
        } else {
            json!({ "type": "string", "description": part.description })
        };
        properties.insert(part.name.to_owned(), schema);
        if part.required {
            required.push(part.name);
        }
    }
    json!({ "type": "object", "properties": properties, "required": required })
}

/// `POST /api/v1/me/remove-photo` → `post_me_remove_photo`.
fn operation_id(method: &str, path: &str) -> String {
    let words: Vec<String> = path
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != "api" && *segment != "v1")
        .map(|segment| {
            segment
                .trim_start_matches('{')
                .trim_end_matches('}')
                .replace('-', "_")
        })
        .collect();
    format!("{}_{}", method.to_lowercase(), words.join("_"))
}
