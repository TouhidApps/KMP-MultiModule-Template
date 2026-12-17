package bd.kmp.auth.presentation.code

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.ui.customUI.FormColumn
import bd.kmp.ui.customUI.FormTextField
import bd.kmp.ui.customUI.FormErrorText
import bd.kmp.auth.presentation.components.authMessage
import bd.kmp.auth.presentation.components.fieldMessage
import bd.kmp.auth.presentation.components.general
import bd.kmp.auth.presentation.components.on
import bd.kmp.common.localization.Strings
import bd.kmp.ui.customUI.ProgressUi
import bd.kmp.ui.nav.Route
import bd.kmp.ui.rememberScreenEnv

@Composable
fun EmailCodeScreen(contract: EmailCodeContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()

    LaunchedEffect(contract) {
        contract.actions.collect { action ->
            when (action) {
                EmailCodeActions.SignedIn -> env.navigate(Route.Home)
            }
        }
    }

    EmailCodeContent(state = state, strings = env.strings, onEvent = contract::onEvent)
    ProgressUi(state.isLoading)
}

@Composable
internal fun EmailCodeContent(state: EmailCodeState, strings: Strings, onEvent: (EmailCodeEvents) -> Unit) {
    FormColumn {
        Text(strings.signInWithCode, style = MaterialTheme.typography.headlineMedium)
        if (state.codeSent) {
            Text(strings.codeSentTo(state.email.trim()), style = MaterialTheme.typography.bodyMedium)
            FormTextField(
                value = state.code,
                onValueChange = { onEvent(EmailCodeEvents.CodeChanged(it)) },
                label = strings.code,
                keyboardType = KeyboardType.NumberPassword,
                error = strings.fieldMessage(AuthField.Code).takeIf { state.error.on(AuthField.Code) },
                onDone = { onEvent(EmailCodeEvents.Verify) },
            )
            FormErrorText(state.error.general?.let(strings::authMessage))
            Button(
                onClick = { onEvent(EmailCodeEvents.Verify) },
                enabled = !state.isLoading,
                modifier = Modifier.fillMaxWidth(),
            ) { Text(strings.signIn) }
            TextButton(onClick = { onEvent(EmailCodeEvents.SendCode) }, modifier = Modifier.fillMaxWidth()) {
                Text(strings.resendCode)
            }
            TextButton(onClick = { onEvent(EmailCodeEvents.ChangeEmail) }, modifier = Modifier.fillMaxWidth()) {
                Text(strings.useAnotherEmail)
            }
        } else {
            Text(strings.signInWithCodeHint, style = MaterialTheme.typography.bodyMedium)
            FormTextField(
                value = state.email,
                onValueChange = { onEvent(EmailCodeEvents.EmailChanged(it)) },
                label = strings.email,
                keyboardType = KeyboardType.Email,
                error = strings.fieldMessage(AuthField.Email).takeIf { state.error.on(AuthField.Email) },
                onDone = { onEvent(EmailCodeEvents.SendCode) },
            )
            FormErrorText(state.error.general?.let(strings::authMessage))
            Button(
                onClick = { onEvent(EmailCodeEvents.SendCode) },
                enabled = !state.isLoading,
                modifier = Modifier.fillMaxWidth(),
            ) { Text(strings.sendCode) }
        }
    }
}
