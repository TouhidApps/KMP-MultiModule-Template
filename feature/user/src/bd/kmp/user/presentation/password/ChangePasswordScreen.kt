package bd.kmp.user.presentation.password

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.common.localization.Strings
import bd.kmp.ui.customUI.FormColumn
import bd.kmp.ui.customUI.FormErrorText
import bd.kmp.ui.customUI.PasswordTextField
import bd.kmp.ui.customUI.ProgressUi
import bd.kmp.ui.nav.Route
import bd.kmp.ui.rememberScreenEnv
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.presentation.components.DoneMessage
import bd.kmp.user.presentation.components.general
import bd.kmp.user.presentation.components.under

@Composable
fun ChangePasswordScreen(contract: ChangePasswordContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()
    if (state.isDone) {
        DoneMessage(env.strings.passwordChanged) { env.navigate(Route.Back) }
    } else {
        ChangePasswordContent(state, env.strings, contract::onEvent)
    }
    ProgressUi(state.isLoading)
}

@Composable
fun ChangePasswordContent(state: ChangePasswordState, strings: Strings, onEvent: (ChangePasswordEvents) -> Unit) {
    val submit = { onEvent(ChangePasswordEvents.Submit) }
    FormColumn {
        if (state.hasPassword) {
            PasswordTextField(
                value = state.current,
                onValueChange = { onEvent(ChangePasswordEvents.CurrentChanged(it)) },
                error = strings.under(state.error, UserField.CurrentPassword),
                onDone = null,
                label = strings.currentPassword,
            )
        } else {
            Text(strings.setPasswordHint, style = MaterialTheme.typography.bodyMedium)
        }
        PasswordTextField(
            value = state.new,
            onValueChange = { onEvent(ChangePasswordEvents.NewChanged(it)) },
            error = strings.under(state.error, UserField.NewPassword),
            onDone = submit,
            label = strings.newPassword,
        )
        FormErrorText(strings.general(state.error, UserField.CurrentPassword, UserField.NewPassword))
        Button(onClick = submit, enabled = !state.isLoading, modifier = Modifier.fillMaxWidth()) {
            Text(if (state.hasPassword) strings.changePassword else strings.setPassword)
        }
    }
}
