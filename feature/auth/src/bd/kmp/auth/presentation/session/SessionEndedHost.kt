package bd.kmp.auth.presentation.session

import bd.kmp.ui.dialog.ConfirmDialog
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import bd.kmp.network.SessionSignal
import bd.kmp.ui.nav.LocalNavigator
import bd.kmp.ui.nav.LocalStrings
import bd.kmp.ui.nav.Route
import org.koin.compose.koinInject

/**
 * The one app-level observer of [SessionSignal]: when the server refuses the
 * refresh token, the tokens are already gone, so this tells the user and
 * offers sign-in. Placed once in MainNavigation's overlay by app/shared.
 */
@Composable
fun SessionEndedHost() {
    val signal: SessionSignal = koinInject()
    val navigate = LocalNavigator.current
    val strings = LocalStrings.current
    var visible by rememberSaveable { mutableStateOf(false) }

    LaunchedEffect(signal) {
        signal.signedOut.collect { visible = true }
    }

    if (visible) {
        ConfirmDialog(
            title = strings.sessionEndedTitle,
            message = strings.sessionEndedMessage,
            confirmText = strings.signIn,
            dismissText = strings.later,
            onDismiss = { visible = false },
            onConfirm = {
                visible = false
                navigate(Route.SignIn)
            },
        )
    }
}
