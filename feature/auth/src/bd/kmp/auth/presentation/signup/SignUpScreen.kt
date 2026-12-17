package bd.kmp.auth.presentation.signup

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.KeyboardType
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.auth.presentation.components.AuthForm
import bd.kmp.auth.presentation.components.AuthTextField
import bd.kmp.auth.presentation.components.FormError
import bd.kmp.auth.presentation.components.LegalPage
import bd.kmp.auth.presentation.components.PasswordField
import bd.kmp.auth.presentation.components.authMessage
import bd.kmp.auth.presentation.components.fieldMessage
import bd.kmp.auth.presentation.components.general
import bd.kmp.auth.presentation.components.legalUrl
import bd.kmp.auth.presentation.components.on
import bd.kmp.common.localization.Strings
import bd.kmp.ui.LocalizationManager
import bd.kmp.ui.customUI.ProgressUi
import bd.kmp.ui.env.LocalAppEnvironment
import bd.kmp.ui.nav.Route
import bd.kmp.ui.rememberScreenEnv

@Composable
fun SignUpScreen(contract: SignUpContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()
    val uriHandler = LocalUriHandler.current
    val webUrl = LocalAppEnvironment.current.webUrl

    LaunchedEffect(contract) {
        contract.actions.collect { action ->
            when (action) {
                SignUpActions.SignedIn -> env.navigate(Route.Home)
            }
        }
    }

    SignUpContent(
        state = state,
        strings = env.strings,
        onEvent = contract::onEvent,
        onOpenLegal = { page -> uriHandler.openUri(legalUrl(webUrl, LocalizationManager.currentLanguage, page)) },
        onSignIn = { env.navigate(Route.Back) },
    )
    ProgressUi(state.isLoading)
}

@Composable
internal fun SignUpContent(
    state: SignUpState,
    strings: Strings,
    onEvent: (SignUpEvents) -> Unit,
    onOpenLegal: (LegalPage) -> Unit,
    onSignIn: () -> Unit,
) {
    AuthForm {
        Text(strings.createAccount, style = MaterialTheme.typography.headlineMedium)
        AuthTextField(
            value = state.name,
            onValueChange = { onEvent(SignUpEvents.NameChanged(it)) },
            label = strings.nameOptional,
            keyboardType = KeyboardType.Text,
            error = strings.fieldMessage(AuthField.Name).takeIf { state.error.on(AuthField.Name) },
        )
        AuthTextField(
            value = state.email,
            onValueChange = { onEvent(SignUpEvents.EmailChanged(it)) },
            label = strings.email,
            keyboardType = KeyboardType.Email,
            error = strings.fieldMessage(AuthField.Email).takeIf { state.error.on(AuthField.Email) },
        )
        PasswordField(
            value = state.password,
            onValueChange = { onEvent(SignUpEvents.PasswordChanged(it)) },
            error = strings.fieldMessage(AuthField.Password).takeIf { state.error.on(AuthField.Password) },
            onDone = {},
        )
        TermsCheckbox(state, strings, onEvent, onOpenLegal)
        FormError(state.error.general?.let(strings::authMessage))
        Button(
            onClick = { onEvent(SignUpEvents.Submit) },
            enabled = !state.isLoading,
            modifier = Modifier.fillMaxWidth(),
        ) { Text(strings.createAccount) }
        TextButton(onClick = onSignIn, modifier = Modifier.fillMaxWidth()) { Text(strings.haveAccount) }
    }
}

/** Required: sign-up records that the user accepted the versions in effect. */
@Composable
private fun TermsCheckbox(
    state: SignUpState,
    strings: Strings,
    onEvent: (SignUpEvents) -> Unit,
    onOpenLegal: (LegalPage) -> Unit,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.fillMaxWidth().toggleable(
            value = state.acceptedTerms,
            role = Role.Checkbox,
            onValueChange = { onEvent(SignUpEvents.TermsChanged(it)) },
        ),
    ) {
        Checkbox(checked = state.acceptedTerms, onCheckedChange = null)
        Text(strings.agreeToTerms, style = MaterialTheme.typography.bodyMedium)
    }
    if (state.error.on(AuthField.Terms)) FormError(strings.fieldMessage(AuthField.Terms))
    Row {
        TextButton(onClick = { onOpenLegal(LegalPage.Terms) }) { Text(strings.termsOfService) }
        TextButton(onClick = { onOpenLegal(LegalPage.Privacy) }) { Text(strings.privacyPolicy) }
    }
}
