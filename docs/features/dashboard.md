# Dashboard

Status: **done** (roadmap step 5.10). Backend: `backend/rust-topcoat`.

## What it does

`/admin` is the first page after sign-in. Each card is one number and a link to
the page it comes from:

| Group | Cards |
|---|---|
| People | Total users, Devices, Sign-ins, Open feedback |
| App and website | Active installs, Website visits, Store button clicks, Last push opened; charts of installs and visits per day |
| Health | Server, Last backup, App errors, Server errors, Failed outgoing calls, Refused API calls, Maintenance |

Above the cards: admins waiting for approval and new feedback. Below: the latest
audit log entries.

## Rules

- A card shows only to admins who may open its page. The dashboard itself needs
  no permission.
- **What is off has no card:** app analytics, web analytics and app errors when
  they do not collect, refused calls when rate limits do not block, the last
  backup when its schedule is paused, and the push rate before the first push.
- A removed module takes its cards with it. A group without cards has no heading.
- **Check** marks a card that needs a look: a server problem, a new error in the
  last 24 hours, 10% of outgoing calls failing, or maintenance being on.
- A card that can't be loaded says so; the rest of the page still works.
- The cards are loaded four at a time, so that one page never takes every
  database connection.

## Adding cards

In the feature's page file, next to `MODULE`:

```rust
pub const DASHBOARD: DashboardPart = DashboardPart {
    module: MODULE,
    group: Group::People,
    load: |cx| Box::pin(summary(cx)),
};

async fn summary(cx: &Cx) -> AppResult<Summary> {
    let count = state(cx).things.count(&signed_in(cx).actor()).await?;
    Ok(Card::new("Things", number(count), "in total").into())
}
```

Then add it to `parts()` in `crates/web/src/dashboard.rs`. The link and the
permission come from the module's first sidebar entry. Return
`Summary::default()` while the feature is off. Keep the queries cheap: they run
each time somebody opens the dashboard.

## Where things are

| Piece | Path (in `backend/rust-topcoat`) |
|---|---|
| Parts, groups, loading | `crates/web/src/dashboard.rs` |
| The page and the card | `crates/web/src/app/admin.rs` |
| Each feature's cards | `DASHBOARD` in `crates/web/src/app/admin/<feature>.rs` |

## Tests

`crates/web/tests/dashboard_test.rs` (cards, permissions, what is off) and
`crates/web/src/dashboard.rs` (the list, a part that fails).
