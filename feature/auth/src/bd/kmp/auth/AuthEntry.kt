package bd.kmp.auth

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import bd.kmp.auth.presentation.code.EmailCodeScreen
import bd.kmp.auth.presentation.code.EmailCodeViewModel
import bd.kmp.auth.presentation.signin.SignInScreen
import bd.kmp.auth.presentation.signin.SignInViewModel
import bd.kmp.auth.presentation.signup.SignUpScreen
import bd.kmp.auth.presentation.signup.SignUpViewModel
import bd.kmp.ui.nav.Route
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

fun EntryProviderScope<NavKey>.authEntry() {
    entry<Route.SignIn> {
        SignInScreen(koinViewModel<SignInViewModel>())
    }
    entry<Route.SignUp> {
        SignUpScreen(koinViewModel<SignUpViewModel>())
    }
    entry<Route.EmailCode> { key ->
        EmailCodeScreen(koinViewModel<EmailCodeViewModel> { parametersOf(key.email) })
    }
}
