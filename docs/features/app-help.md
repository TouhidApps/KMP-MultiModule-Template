# App help: questions and answers, and feedback

Status: **done** (roadmap step 7.8). App: `feature/help`, with the shared
image picker in `core/ui`. API: [FAQs](faqs.md) and [feedback](feedback.md).

## What it does

- **More → Help** opens the questions and answers in the app's language,
  as rows that open one at a time. Answers use the backend's Markdown
  (`MarkdownText`, see [app notices](app-notices.md)). A **Send feedback**
  button sits above the list, so it works even when the list can't load.
- **Send feedback** is a form:
  - **Topic** (required): something doesn't work, an idea, a question, a
    complaint, praise, something else.
  - **Message**: 5 to 5,000 characters.
  - **Email for a reply** (optional): only when signed out; signed in, the
    server answers to the account's email.
  - **Screenshot** (optional): the phone's picker. The picture is sent as a
    JPEG of at most 2048 px on its longest side, which keeps text readable
    and stays far under the 5 MB limit.
  - **Send**. Thanks are shown after; a failed send keeps everything typed.
- The phone's details go with the message, so admins can reproduce a
  problem: platform, app version and build, OS version, model and language.
  The install's id goes in `X-Installation-Id`, and the user's token when
  signed in (the server takes the sender from these, never from the form).

![Questions and answers](../screenshots/help/faqs-light.png)
![Feedback](../screenshots/help/feedback-light.png)

More (dark, mistakes, offline, sent, Bangla) in `docs/screenshots/help/`.
Render them again with `SCREENSHOTS=1 ./kotlin test -p jvm -m help`.

## Rules

- The form checks what the server checks before sending: a topic, the
  message length, an email that looks like one (up to 254 characters), a
  picture up to 5 MB. A mistake points at its field and clears when that
  field is edited.
- Server answers: `422` points at the field it names; `413` points at the
  screenshot; `429` says "Too many tries. Please wait a few minutes."; no
  connection and server errors show the usual message.
- **Screenshot picker per platform:** the same as the profile photo
  ([app profile](app-profile.md#photo-picker-per-platform)). On the web there
  is no picker yet, so the button is hidden.
- FAQs are saved per language: they show at once and offline, then are
  checked with their `ETag` ([offline cache](offline-cache.md)).

## Where things are

| Piece | Path |
|---|---|
| Models, repositories, use cases (form checks) | `feature/help/src/.../domain/` |
| API (FAQs, multipart feedback), DTOs, error mapping | `feature/help/src/.../data/` |
| Questions and answers, feedback form | `feature/help/src/.../presentation/faq/`, `feedback/` |
| Image picker (Android, iOS, desktop) | `core/ui/src*/bd/kmp/ui/picker/` (`rememberImagePicker(maxSide)`) |
| Routes `Help`, `Feedback` | `core/ui/src/bd/kmp/ui/nav/Route.kt` |

## Tests

`SendFeedbackUseCaseTest` (every form check), `HelpRepositoriesTest`
(the FAQ query, every multipart part and header, `422`, `413`, `429`,
offline), `HelpViewModelsTest` (FAQs, email only when signed out, sending,
mistakes, keeping the text, removing the screenshot), `ImageSizeTest`
(`core/ui`), `HelpScreenshotsTest`.

Not tried against the running backend (it isn't running here), and the
picker was not tried on a phone in this step.
