# OpenAPI

Roadmap step 9.2. `backend/rust-topcoat/openapi.json` is an OpenAPI 3.1
document of the JSON API: every `/api/v1/*` route and `/health`. It is
generated from the code and checked by tests, so it can't drift. Use it to:
- read the API;
- generate a client (for example `openapi-generator` with its `kotlin` client);
- import it into Postman, Bruno or Insomnia;
- view it in Swagger UI or Redoc.

## Where it comes from

- **Schemas** come from the request and response types the handlers really
  use: `#[derive(JsonSchema)]` from `schemars`. Field names, optional fields
  and nullable fields follow the types' serde attributes (`rename_all`,
  `default`, `skip_serializing_if`). Request bodies use the "deserialize" view,
  answers the "serialize" view.
- **Operations** are described next to their handlers. Each API module has an
  `api_doc()` with the route's tag, summary, auth, parameters, body, answer and
  its own error codes:

  ```rust
  /// This route in `openapi.json`.
  pub(crate) fn api_doc() -> Vec<Operation> {
      vec![
          Operation::get("/api/v1/faqs", "content", "The FAQs, in order")
              .locale()
              .etag()
              .answers::<FaqsDto>(200),
      ]
  }
  ```

- `crates/web/src/openapi.rs` collects them (`operations()`) and builds the
  document (`document()`). It adds what every route shares:
  - the `{data, error}` envelope around each answer;
  - `ErrorEnvelope` for errors;
  - `400` and `422` when there is a body;
  - `401` when a token is needed or accepted;
  - `429` on every `/api` route.
- Builder methods:
  - `auth(Auth::Bearer | OptionalBearer)`;
  - `path_param`, `query`, `required_query`, `locale()`, `installation_id(...)`;
  - `etag()`, which adds `If-None-Match` and `304`;
  - `json_body::<T>()` or `multipart(&[Part])`;
  - `answers::<T>(status)`, `answers_raw::<T>` (no envelope), `answers_empty(204)`;
  - `error(status, "`code`: when")`.

## The tests

`crates/web/tests/openapi_test.rs`:

| Test | Fails when |
|---|---|
| `every_api_route_is_in_the_spec_and_nothing_else` | a route under `/api/` (or `/health`) in the live router has no `api_doc()` entry, or an entry has no route. It lists them |
| `every_path_parameter_is_described` | a `{name}` in a path has no `path_param` |
| `every_reference_points_at_a_schema_with_its_own_name` | a `$ref` points nowhere, or two types share a name (schemars would call the second `Name2`) |
| `openapi_json_matches_the_code` | the committed `openapi.json` differs from what the code generates |

The same tests run in CI ([backend CI](backend-ci.md)).

## Adding or changing a route

1. Add `#[derive(JsonSchema)]` next to `Serialize`/`Deserialize` on its
   request and response types.
2. Describe the route in its module's `api_doc()`. A new module also goes
   in `operations()` in `openapi.rs`.
3. Regenerate and commit:

   ```sh
   cd backend/rust-topcoat
   UPDATE_OPENAPI=1 cargo test -p app-web --test openapi_test
   git add openapi.json
   ```

- Two types with the same name: give one a name that reads well in the spec,
  with `#[schemars(rename = "LegalStatus")]`. The Rust name stays.
- A field whose type has no schema: add `#[schemars(with = "String")]` (or the
  matching type) on the field.
- Admin pages and the website are HTML, not part of the API, so they are not in
  the document.
