package bd.kmp.notice.presentation.banner

import bd.kmp.ui.nav.Route

private const val NOTICES = "notices"
private val NOTICE_ID = Regex("^[A-Za-z0-9_-]{1,100}$")

/** The screen a banner's `app:` link names, or null when this app has no such screen. */
fun routeFor(path: String): Route? {
    val parts = path.split('/')
    if (parts.size == 2 && parts[0] == NOTICES) {
        return parts[1].takeIf { NOTICE_ID.matches(it) }?.let { Route.NoticeDetails(it) }
    }
    return when (path) {
        "home" -> Route.Home
        NOTICES -> Route.Notices
        "notifications" -> Route.Notification
        "profile" -> Route.Profile
        "settings" -> Route.Settings
        "more" -> Route.More
        "language" -> Route.Language
        "about" -> Route.About
        else -> null
    }
}
