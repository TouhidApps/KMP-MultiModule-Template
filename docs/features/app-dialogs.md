# Shared dialogs

Status: **done** (roadmap step 7.11). App only: `core/ui`
(`core/ui/src/bd/kmp/ui/dialog/AppDialogs.kt`).

## What it does

Three dialogs that every feature uses, so they all look and behave the same:

| Dialog | For | Buttons |
|---|---|---|
| `ConfirmDialog` | asking before an action | confirm and cancel; `dismissText = null` leaves one button |
| `ConfirmDialog(tone = DialogTone.Danger)` | deleting, or anything that can't be undone | a filled red confirm button and a warning icon |
| `InfoDialog` | telling something | one button, **OK** by default |
| `ChoiceDialog` | picking one of a few options | a radio list, **OK** and **Cancel** |

- Built on Material 3's `AlertDialog`, with the theme's colors, so dark mode
  and both languages work. The default buttons (**Cancel**, **OK**) follow the
  app language.
- `dismissible = false`: back and taps outside don't close it (a force update).
- `ChoiceDialog` starts on the current value. **OK** stays off until something
  is picked, and the pick is sent only on **OK**, so **Cancel** keeps the
  current value.
- The warning icon is read as "Warning" by screen readers. Each choice row is
  at least 48 dp high and announced as a radio button.

## In the app

- **Delete account** asks once more, in the danger style, before deleting.
  This includes when the keyboard's **Done** key submits.
- **Remove photo** asks before removing the profile photo.
- The session-ended dialog, the update and maintenance dialogs, the welcome
  dialog and About's "this opens your browser" dialog now use these dialogs.
  The old `MyAlertDialog` is gone.

![Confirm](../screenshots/dialogs/confirm-light.png)
![Delete account, danger](../screenshots/dialogs/danger-light.png)
![Delete account, dark](../screenshots/dialogs/danger-dark.png)
![Delete account, Bangla](../screenshots/dialogs/danger-bn-light.png)
![Choice](../screenshots/dialogs/choice-light.png)
![Info](../screenshots/dialogs/info-light.png)

More: `choice-dark.png` and `confirm-dark.png` in the same folder.

## Rules for new dialogs

- Use these three only, never a raw `AlertDialog` or `Dialog`.
- Use the danger tone for anything that deletes or can't be undone. Every way
  to start that action goes through the confirm.
- A confirm in front of a single event can be a `rememberSaveable` flag in the
  screen, so the ViewModel only gets the confirmed event. A dialog the
  ViewModel decides on (an error, an app-status alert) lives in its `State`.
- All text comes from `Strings`.

## Tests

- `AppDialogsTest`: Compose UI tests (`runComposeUiTest`, the project's first)
  in `core/ui/test@jvm`. They cover confirm and cancel, the danger icon, one
  button, info, a choice that needs a pick, and cancel keeping the value.
- `DeleteAccountConfirmTest` (`feature/user/test@jvm`): the account is
  deleted only after the confirm, and cancel keeps it.
- Screenshots: `SCREENSHOTS=1 ./kotlin test -p jvm -m ui`. Each one captures
  the dialog's own window, with a grey backdrop in place of the real screen
  behind it.
