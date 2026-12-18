package bd.kmp.ui.nav

import androidx.navigation3.runtime.NavKey
import bd.kmp.common.localization.Strings

/** The top bar title for the screen on top of the back stack. */
fun NavKey?.screenTitle(strings: Strings): String = when (this) {
    is Route.Home -> strings.appName
    is Route.Language -> strings.language
    is Route.FlowerList -> strings.flowerList
    is Route.FlowerDetails -> strings.flowerDetails
    is Route.About -> strings.titleAboutUs
    is Route.AboutNext -> data?.title ?: strings.titleAboutUs
    is Route.More -> strings.more
    is Route.Settings -> strings.settings
    is Route.Notification -> strings.notifications
    is Route.Notices -> strings.notices
    is Route.NoticeDetails -> strings.notice
    is Route.Help -> strings.help
    is Route.Feedback -> strings.sendFeedback
    is Route.SignIn -> strings.account
    is Route.SignUp -> strings.createAccount
    is Route.EmailCode -> strings.signInWithCode
    is Route.Profile -> strings.profile
    is Route.ChangePassword -> if (hasPassword) strings.changePassword else strings.setPassword
    is Route.ChangeEmail -> strings.changeEmail
    is Route.DeleteAccount -> strings.deleteAccount
    else -> strings.appName
}
