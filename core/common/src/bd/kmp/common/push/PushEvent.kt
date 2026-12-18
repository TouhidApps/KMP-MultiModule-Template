package bd.kmp.common.push

/** What happened to a push, as `POST api/v1/push/events` names it. */
enum class PushEvent(val key: String) {
    /** Shown on the phone (Android only: iOS shows pushes itself). */
    Received("received"),

    /** Tapped in the system tray. */
    Opened("opened"),

    /** Tapped in the app's notification list. */
    ListOpened("list_opened"),
}

/** Sends push events in batches; never blocks or throws. Bound by feature/notification. */
fun interface PushEventReporter {
    fun report(pushId: String, event: PushEvent)
}
