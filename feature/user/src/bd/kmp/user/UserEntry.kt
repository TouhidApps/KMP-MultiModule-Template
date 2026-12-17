package bd.kmp.user

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import bd.kmp.ui.nav.Route
import bd.kmp.user.presentation.deleteaccount.DeleteAccountScreen
import bd.kmp.user.presentation.deleteaccount.DeleteAccountViewModel
import bd.kmp.user.presentation.email.ChangeEmailScreen
import bd.kmp.user.presentation.email.ChangeEmailViewModel
import bd.kmp.user.presentation.password.ChangePasswordScreen
import bd.kmp.user.presentation.password.ChangePasswordViewModel
import bd.kmp.user.presentation.profile.ProfileScreen
import bd.kmp.user.presentation.profile.ProfileViewModel
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

fun EntryProviderScope<NavKey>.userEntry() {
    entry<Route.Profile> {
        ProfileScreen(koinViewModel<ProfileViewModel>())
    }
    entry<Route.ChangePassword> { key ->
        ChangePasswordScreen(koinViewModel<ChangePasswordViewModel> { parametersOf(key.hasPassword) })
    }
    entry<Route.ChangeEmail> {
        ChangeEmailScreen(koinViewModel<ChangeEmailViewModel>())
    }
    entry<Route.DeleteAccount> { key ->
        DeleteAccountScreen(koinViewModel<DeleteAccountViewModel> { parametersOf(key.hasPassword) })
    }
}
