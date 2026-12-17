package bd.kmp.user.presentation.email

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.common.localization.Strings
import bd.kmp.ui.customUI.FormColumn
import bd.kmp.ui.customUI.FormErrorText
import bd.kmp.ui.customUI.FormTextField
import bd.kmp.ui.customUI.ProgressUi
import bd.kmp.ui.nav.Route
import bd.kmp.ui.rememberScreenEnv
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.presentation.components.DoneMessage
import bd.kmp.user.presentation.components.general
import bd.kmp.user.presentation.components.under

@Composable
fun ChangeEmailScreen(contract: ChangeEmailContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()
    if (state.isDone) {
        DoneMessage(env.strings.emailChanged) { env.navigate(Route.Back) }
    } else {
        ChangeEmailContent(state, env.strings, contract::onEvent)
    }
    ProgressUi(state.isLoading)
}

@Composable
fun ChangeEmailContent(state: ChangeEmailState, strings: Strings, onEvent: (ChangeEmailEvents) -> Unit) {
    FormColumn {
        if (!state.codeSent) {
            Text(strings.changeEmailHint, style = MaterialTheme.typography.bodyMedium)
            FormTextField(
                value = state.email,
                onValueChange = { onEvent(ChangeEmailEvents.EmailChanged(it)) },
                label = strings.newEmail,
                keyboardType = KeyboardType.Email,
                error = strings.under(state.error, UserField.Email),
                onDone = { onEvent(ChangeEmailEvents.SendCode) },
            )
            FormErrorText(strings.general(state.error, UserField.Email))
            Button(onClick = { onEvent(ChangeEmailEvents.SendCode) }, modifier = Modifier.fillMaxWidth()) {
                Text(strings.sendCode)
            }
        } else {
            Text(strings.codeSentTo(state.email.trim()), style = MaterialTheme.typography.bodyMedium)
            FormTextField(
                value = state.code,
                onValueChange = { onEvent(ChangeEmailEvents.CodeChanged(it)) },
                label = strings.code,
                keyboardType = KeyboardType.NumberPassword,
                error = strings.under(state.error, UserField.Code),
                onDone = { onEvent(ChangeEmailEvents.Confirm) },
            )
            FormErrorText(strings.general(state.error, UserField.Code))
            Button(onClick = { onEvent(ChangeEmailEvents.Confirm) }, modifier = Modifier.fillMaxWidth()) {
                Text(strings.changeEmail)
            }
            TextButton(onClick = { onEvent(ChangeEmailEvents.SendCode) }) { Text(strings.resendCode) }
            TextButton(onClick = { onEvent(ChangeEmailEvents.UseAnotherEmail) }) { Text(strings.useAnotherEmail) }
        }
    }
}
