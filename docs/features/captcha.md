# Captcha (a small sum)

Status: **done**. Backend: `backend/rust-topcoat`. Our own: no outside service,
no cookie, no tracking.

## What it does

Public forms show a small sum as a picture, such as `4+3=?`, with a box for the
answer. Nothing else is done with the form until the answer is right.

| Form | Address |
|---|---|
| Admin sign-in | `/auth/login` |
| Admin registration | `/auth/register` |
| Sign-in code by email | `/auth/email-code/send` |
| Forgotten password | `/auth/forgot-password` |
| Contact, English and Bangla | `/contact` |

Not on the steps after these (entering the code, two-step sign-in, the new
password): each needs a code or link that was sent before. **Send a new code**
goes back to the first step, so it asks for a new sum.

## Rules

- The numbers are 1 to 9, with `+` or `-`; the answer is 0 to 18. Western and
  Bangla digits are accepted.
- The server draws each picture when the form is opened, with random numbers,
  places, sizes, tilts, colours, lines and dots. No picture is stored.
- A sum works **once**, right or wrong, and for 20 minutes. After a mistake
  anywhere in the form, there is a new one. What was typed stays, except
  passwords.
- **Can't read it? Show another** gets a new picture. The contact page has no
  JavaScript: reload it instead.
- Wrong sums on the two sign-in forms are in
  [login analytics](login-analytics.md) as `wrong_captcha`.

## How it works

The form holds a token: a random id, when it expires, and a signature made with
`FILES_SIGNING_KEY`. The numbers are computed from the token and that key, so the
page does not contain them and any server can check the answer. Only used tokens
are stored (`used_captchas`), and they are deleted after they expire, when later
answers come in.

Changing `FILES_SIGNING_KEY` makes the sums on open forms wrong; people get a new
one.

## Limits

- It stops simple scripts. A program that reads pictures can solve it, and a
  blind guess is right up to about 1 time in 10. The limits per email and
  address are what stop password guessing; keep them.
- **Blind people can't solve it.** The picture's text says only that it is a sum,
  or a script could read it. Give them another way in, such as an admin who
  creates the account, or add a spoken version.
- The app's API (`/api/v1/auth/...`) has no sum. It has [its own limits](rate-limits.md).

## Adding it to a form

1. Put `captcha_field(wrong: ...)` above the submit button.
2. Add `#[serde(flatten)] captcha: CaptchaInput` to the form's input.
3. First thing in the route: `if !input.captcha.is_solved(cx).await? { ... }`,
   showing the form again with `wrong: true`.
4. Add the address to `with_solved_sum` in `crates/web/tests/common/mod.rs`, and
   to `captcha_test.rs`.

## Using another captcha

The forms only know the trait `Captcha` (`new_challenge` and `check`). To replace
the sum, for example with [ALTCHA](https://altcha.org), which you host yourself:

1. Add `crates/domain/src/captcha/altcha.rs` with a type that implements
   `Captcha`. `check` gets the form's fields `captcha_token` and `captcha`. Give
   each challenge a UUID and an expiry, and pass them to `UsedCaptchas`, so a
   solved one works once.
2. Add a variant to `Challenge`. The compiler then points at `captcha_field` in
   `crates/web/src/ui/captcha.rs`: draw its widget there, with the result in a
   field named `captcha`, and serve its script from this server.
3. Return it from `captcha(...)` in `crates/web/src/state.rs`.
4. Change `with_solved_sum` in `crates/web/tests/common/mod.rs` to solve it, and
   the tests that look for the picture.

The forms, login analytics and the table stay as they are. ALTCHA needs
JavaScript, and the contact page has none: load the script there too, or keep
the sum for that page. A service such as Turnstile fits as well; its `check`
calls the service, so put that type in `crates/infrastructure`.

## Where things are

| Piece | Path (in `backend/rust-topcoat`) |
|---|---|
| The interface `Captcha` | `crates/domain/src/captcha/mod.rs` |
| Which one is used | `captcha(...)` in `crates/web/src/state.rs` |
| Tokens, sums, checking | `crates/domain/src/captcha/sum.rs` |
| Used tokens | `migrations/20260101000034_create_used_captchas.sql`, `crates/infrastructure/src/postgres/captcha.rs` |
| The picture | `crates/web/src/ui/captcha_image.rs` |
| The form field | `crates/web/src/ui/captcha.rs` |
| Another picture | `crates/web/src/app/auth/captcha.rs` |

## Off in the preview

`PREVIEW_CAPTCHA=off cargo run -p app-web --example preview` accepts any answer, to
look at the admin pages with a script or a browser tool. The server has no such
switch.

## Tests

- Domain (`captcha/`): once, late, made-up and wrong answers, Bangla digits.
- HTTP: `crates/web/tests/captcha_test.rs` (every form).
- PostgreSQL: `a_captcha_is_used_once_and_forgotten_when_it_expired`.
- To look at pictures: `cargo test -p app-web --lib save_examples -- --ignored`
  writes `target/captcha-*.png`.
