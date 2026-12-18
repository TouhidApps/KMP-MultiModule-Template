package bd.kmp.notification.domain.model

/** The app pages a push may open, by the server's keys (`DeepLinkScreen`). */
enum class AppPage(val key: String, val needsId: Boolean = false) {
    Home("home"),
    Notices("notices"),
    NoticeDetails("notice_details", needsId = true),
    Profile("profile"),
    Settings("settings"),
    More("more"),
}

/** What tapping a push (in the tray or the list) does. Anything unknown opens the list. */
sealed interface PushAction {
    data object OpenList : PushAction
    data class OpenPage(val page: AppPage, val param: String? = null) : PushAction

    /** Opens this app's own store page, never a link from the push. */
    data object UpdateApp : PushAction
    data class OpenWeb(val url: String) : PushAction
}

/** A push tapped in the tray. */
data class TappedPush(val pushId: String, val action: PushAction)
