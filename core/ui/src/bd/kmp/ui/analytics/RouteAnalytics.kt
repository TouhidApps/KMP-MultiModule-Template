package bd.kmp.ui.analytics

import bd.kmp.ui.nav.Route

/**
 * The screen's name in analytics and error reports: snake_case, stable, and
 * never with an id or other value from the route. Null for [Route.Back].
 * The `when` is exhaustive, so a new route doesn't build without a name.
 */
val Route.analyticsName: String?
    get() = when (this) {
        Route.Home -> "home"
        Route.Language -> "language"
        Route.FlowerList -> "flower_list"
        is Route.FlowerDetails -> "flower_details"
        Route.About -> "about"
        is Route.AboutNext -> "about_next"
        Route.More -> "more"
        Route.Settings -> "settings"
        Route.Notification -> "notifications"
        Route.Notices -> "notices"
        is Route.NoticeDetails -> "notice_details"
        Route.Help -> "help"
        Route.Feedback -> "feedback"
        Route.SignIn -> "sign_in"
        Route.SignUp -> "sign_up"
        is Route.EmailCode -> "email_code"
        Route.Profile -> "profile"
        is Route.ChangePassword -> "change_password"
        Route.ChangeEmail -> "change_email"
        is Route.DeleteAccount -> "delete_account"
        Route.Back -> null
    }
