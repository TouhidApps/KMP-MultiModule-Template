package bd.kmp.user.presentation.deleteaccount

import bd.kmp.ui.dialog.DialogTone
import bd.kmp.ui.dialog.ConfirmDialog
import androidx.compose.runtime.setValue
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import bd.kmp.ui.customUI.PasswordTextField
import bd.kmp.ui.customUI.ProgressUi
import bd.kmp.ui.nav.Route
import bd.kmp.ui.rememberScreenEnv
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.presentation.components.DoneMessage
import bd.kmp.user.presentation.components.general
import bd.kmp.user.presentation.components.under

@Composable
fun DeleteAccountScreen(contract: DeleteAccountContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()
    if (state.isDone) {
        // Home clears the back stack, so no screen of the deleted account stays behind.
        DoneMessage(env.strings.accountDeleted) { env.navigate(Route.Home) }
    } else {
        DeleteAccountContent(state, env.strings, contract::onEvent)
    }
    ProgressUi(state.isLoading)
}

@Composable
fun DeleteAccountContent(state: DeleteAccountState, strings: Strings, onEvent: (DeleteAccountEvents) -> Unit) {
    // Every way to delete (the button, the keyboard's Done) asks once more first.
    var confirming by rememberSaveable { mutableStateOf(false) }
    val delete = { confirming = true }
    if (confirming) {
        ConfirmDialog(
            title = strings.deleteAccountConfirmTitle,
            message = strings.deleteAccountWarning,
            confirmText = strings.deleteMyAccount,
            tone = DialogTone.Danger,
            onConfirm = {
                confirming = false
                onEvent(DeleteAccountEvents.Delete)
            },
            onDismiss = { confirming = false },
        )
    }
    FormColumn {
        Text(strings.deleteAccountWarning, color = MaterialTheme.colorScheme.error)
        when {
            state.hasPassword -> PasswordTextField(
                value = state.password,
                onValueChange = { onEvent(DeleteAccountEvents.PasswordChanged(it)) },
                error = strings.under(state.error, UserField.Password),
                onDone = delete,
            )
            !state.codeSent -> {
                Text(strings.deleteAccountWithCodeHint, style = MaterialTheme.typography.bodyMedium)
                OutlinedButton(onClick = { onEvent(DeleteAccountEvents.SendCode) }, modifier = Modifier.fillMaxWidth()) {
                    Text(strings.sendCode)
                }
            }
            else -> {
                FormTextField(
                    value = state.code,
                    onValueChange = { onEvent(DeleteAccountEvents.CodeChanged(it)) },
                    label = strings.code,
                    keyboardType = KeyboardType.NumberPassword,
                    error = strings.under(state.error, UserField.Code),
                    onDone = delete,
                )
                TextButton(onClick = { onEvent(DeleteAccountEvents.SendCode) }) { Text(strings.resendCode) }
            }
        }
        FormErrorText(strings.general(state.error, UserField.Password, UserField.Code))
        if (state.hasPassword || state.codeSent) {
            Button(
                onClick = delete,
                enabled = !state.isLoading,
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.error,
                    contentColor = MaterialTheme.colorScheme.onError,
                ),
                modifier = Modifier.fillMaxWidth(),
            ) { Text(strings.deleteMyAccount) }
        }
    }
}
