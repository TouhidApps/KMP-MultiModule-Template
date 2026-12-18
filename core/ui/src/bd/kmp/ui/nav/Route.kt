package bd.kmp.ui.nav

import androidx.navigation3.runtime.NavKey
import kotlinx.serialization.Serializable

/**
 * Every screen in the back stack. Arguments are ids and primitives only; the
 * destination ViewModel loads the model through a use case.
 *
 * Adding a route: add it here, register it in [navSerializersModule], give it
 * a title in [screenTitle], and add its entry in the feature's `*Entry.kt`.
 * `NavSerializationTest` fails if the registration is missing.
 */
@Serializable
sealed class Route : NavKey {

    @Serializable
    data object Home : Route()

    @Serializable
    data object Language : Route()

    @Serializable
    data object FlowerList : Route()

    @Serializable
    data class FlowerDetails(val flowerId: Int) : Route()

    @Serializable
    data object About : Route()

    @Serializable
    data class AboutNext(val data: Data? = null) : Route() {
        @Serializable
        data class Data(
            val title: String? = null,
            val aboutType: String? = null,
        )
    }

    @Serializable
    data object More : Route()

    @Serializable
    data object Settings : Route()

    @Serializable
    data object Notification : Route()

    /** Announcements from the admin (feature/notice). */
    @Serializable
    data object Notices : Route()

    /** One notice; it is loaded from the notices the app has now. */
    @Serializable
    data class NoticeDetails(val noticeId: String) : Route()

    /** Questions and answers, with a way to write to us (feature/help). */
    @Serializable
    data object Help : Route()

    @Serializable
    data object Feedback : Route()

    /** Sign in, or the signed-in account with Sign out (feature/auth). */
    @Serializable
    data object SignIn : Route()

    @Serializable
    data object SignUp : Route()

    /** Sign in with an emailed code; also the "forgot password" path. */
    @Serializable
    data class EmailCode(val email: String = "") : Route()

    /** The signed-in user's profile: photo, name, email (feature/user). */
    @Serializable
    data object Profile : Route()

    /** [hasPassword] false: a code-only account sets its first password. */
    @Serializable
    data class ChangePassword(val hasPassword: Boolean = true) : Route()

    /** Moves the account to another email, confirmed with a code sent there. */
    @Serializable
    data object ChangeEmail : Route()

    /** [hasPassword] false: deletion is confirmed with an emailed code. */
    @Serializable
    data class DeleteAccount(val hasPassword: Boolean = true) : Route()

    /** Not a screen: navigating to it pops the back stack. */
    @Serializable
    data object Back : Route()
}
