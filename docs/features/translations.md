# Translated content

Status: **done** (roadmap step 0.5). Backend: `backend/rust-topcoat`.

## What it does

Content that admins write (settings, and later pages, FAQs, notices, pushes and
email templates) can be written in every language the project offers. The app
and the website read it in the user's language and fall back to the default
language when a translation is missing, so a screen is never empty.

## Languages

`LOCALES` lists the offered languages, comma separated, **default first**:

```env
LOCALES=en,bn        # the template's default: English, then Bangla
```

Codes are `en`, `bn`, `fil` or `pt-BR` (two or three lower-case letters, an
optional upper-case region). A wrong code or a duplicate stops the server at
start. Add a language by appending it; changing the first one changes the
fallback for everything.

On the website each language has its own address (`/bn`, `/bn/faq`) and
the header has a language menu; see
[Landing page → Languages](landing-page.md#languages).

## Types (`app_core::locale`)

| Type | Use |
|---|---|
| `Locale` | One checked code. `native_name()` (`বাংলা`) for tabs and pickers, `is_rtl()` for `dir`. |
| `Locales` | The offered list. `default_locale()`, `find(code)`, `negotiate(accept_language)` (exact → same language without region → default). |
| `Localized` | One text per language. `get(&locale, &locales)` with fallback, `exact(code)`, `validate(&locales, required, max_chars)`, `to_json` / `from_json`, `from_form(name, pairs)`. |

Empty translations are never stored: saving `""` for Bangla removes it, and
reading Bangla then falls back to English.

## Storing it

A translated column is `jsonb`:

```sql
title JSONB NOT NULL DEFAULT '{}'::jsonb   -- {"en": "Hello", "bn": "হ্যালো"}
```

```rust
use sqlx::types::Json;
.bind(Json(&page.title))                     // write
let title: Json<Localized> = row.try_get("title")?;   // read
```

SQL can read one language with `title ->> 'bn'` (for search or sorting).
Validation happens in the domain service, never in SQL: call
`input.validate(&locales, required, max_chars)` and turn each error into a field
error named `<field>[<locale>]` (or `<field>` when `locale` is `None`).

## Admin form widget

```rust
localized_field(
    label: "Title", name: "title",
    locales: &state(cx).site.locales, value: &values.title, errors: &errors,
    multiline: false, required: true, hint: Some("Shown at the top of the page."),
)
```

- One tab per language, labelled with its own name. A grey dot marks an empty
  translation, a red dot one with an error; the first tab with an error opens.
- Empty tabs other than the default show "Empty: English is shown".
- Inputs get `lang` and `dir` (`rtl` for Arabic, Urdu, Persian, Hebrew).
- Each language is sent as `title[en]`, `title[bn]`; read them with
  `Localized::from_form("title", &pairs)` (it returns `None` when the form did
  not contain the field at all).
- No JavaScript: the tabs are radio buttons and CSS ("localized fields" in
  `styles/app.css`, up to 8 languages). The radios belong to a form id that does
  not exist (`form="localized-tabs-only"`), so they are never submitted.

## In the template today

- Settings `settings.about_text` and `settings.disclaimer` are translated
  (`SettingKind::Translated`). Values saved before this change were plain text;
  they are ignored and the default (empty) applies.

## Tests

- `crates/core/src/locale.rs`: codes, list, negotiation, fallback, validation, JSON and form.
- `crates/core/src/config.rs`: `LOCALES` parsing.
- `crates/domain/src/settings/service.rs`: translated settings save and validate per language.
- `crates/web/tests/settings_test.rs`: tabs render, save per language, errors.
- PostgreSQL: `translated_text_round_trips_through_jsonb`.
