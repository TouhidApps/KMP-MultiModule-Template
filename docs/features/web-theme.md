# Theme: System, Light, Dark (admin panel and website)

Every page of the admin panel, the sign-in pages and the website can be drawn
light or dark. Visitors choose **System** (follow the device, the default),
**Light** or **Dark** with a three-button switch (◐ ☀ ☾):
- in the admin account menu (top right) and at the bottom of the phone menu;
- in the website footer, in the page's language (English, Bangla);
- under the sign-in forms.

The choice is kept for a year. It works without JavaScript.

## How it works

- **Storing the choice:** `POST /theme` (`theme=system|light|dark`,
  `back=<path>`) keeps it in the `__Host-theme` cookie, then sends the visitor
  back to the page they were on.
  - Anything else in `theme` gets `400`.
  - A `back` that isn't a path on this site goes to `/`.
  - A form sent from another site is refused (`403`).
  - The form skips htmx (`hx-boost="false"`), so the whole page loads again.
- **Drawing it:** every page has `<html data-theme="system|light|dark">`,
  written by the server from the cookie (`src/theme.rs`).
- **Colours:** `styles/theme.css` gives every colour of the shared palettes a
  light and a dark value. Dark mode flips the greys, turns white cards dark,
  darkens the colour tints and lightens the coloured text. `system` follows
  the device through `prefers-color-scheme`, and `color-scheme` makes form
  controls and scroll bars match.
- **Landing page cache:** the landing page in memory is kept per language,
  cookie answer **and theme**, so no one gets someone else's theme.

## Building new UI (it follows the theme by itself)

- **No `dark:` classes:** pages don't use them. Build with the shared
  palettes (`slate`, `brand`, `rose`, `amber`, `emerald`, `white`) and the
  page is right in both themes.
- **The guard:** `tests/theme_test.rs` fails when the code uses a colour with
  no dark version, such as another palette (`indigo-500`) or a hex value
  (`bg-[#123456]`). To use one anyway, add its light and dark values to
  `styles/theme.css` first.
- **`text-white`** stays white in both themes: it is text on a solid colour.
  `bg-white` is a surface and turns dark.
- **Panels with fixed colours:** a panel meant to look the same in both
  themes (a dark code block, the brand panel on the sign-in page, the dark
  download band, the phone mockup, a chart tooltip) gets the `theme-fixed`
  class. Inside it every colour keeps its light value, as written.
  `theme-fixed-pre` does the same for the `<pre>` blocks inside Markdown.
- **Checking:** look at a new page with the switch on Light and on Dark.

## Files

| What | Where |
|---|---|
| Choice, cookie | `backend/rust-topcoat/crates/web/src/theme.rs` |
| `POST /theme` | `crates/web/src/app/_site/theme.rs` |
| The switch | `crates/web/src/ui/theme_view.rs` (`theme_switch`, `ENGLISH_THEME`); Bangla words in `ui/site_texts.rs` |
| Light and dark colours | `crates/web/styles/theme.css` (imported by `styles/app.css`) |
| Tests | `crates/web/tests/theme_test.rs` |

The KMP app is separate. It follows the device's setting (`core/ui` `AppTheme`).
