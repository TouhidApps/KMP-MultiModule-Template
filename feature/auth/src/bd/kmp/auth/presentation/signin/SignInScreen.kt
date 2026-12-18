package bd.kmp.auth.presentation.signin

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.auth.domain.model.AuthUser
import bd.kmp.auth.domain.model.SocialProvider
import bd.kmp.ui.customUI.FormColumn
import bd.kmp.ui.customUI.FormTextField
import bd.kmp.ui.customUI.FormErrorText
import bd.kmp.ui.customUI.PasswordTextField
import bd.kmp.auth.presentation.components.authMessage
import bd.kmp.auth.presentation.components.fieldMessage
import bd.kmp.auth.presentation.components.general
import bd.kmp.auth.presentation.components.on
import bd.kmp.common.localization.Strings
import bd.kmp.ui.customUI.ProgressUi
import bd.kmp.ui.nav.Route
import bd.kmp.ui.rememberScreenEnv

@Composable
fun SignInScreen(contract: SignInContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()

    LaunchedEffect(contract) {
        contract.actions.collect { action ->
            when (action) {
                SignInActions.SignedIn -> env.navigate(Route.Home)
            }
        }
    }

    val user = state.user
    when {
        state.isCheckingSession -> ProgressUi(true)
        user != null -> AccountContent(
            user = user,
            strings = env.strings,
            onEditProfile = { env.navigate(Route.Profile) },
            onSignOut = { contract.onEvent(SignInEvents.SignOut) },
        )
        else -> SignInContent(
            state = state,
            strings = env.strings,
            onEvent = contract::onEvent,
            onForgotPassword = { env.navigate(Route.EmailCode(state.email.trim())) },
            onCreateAccount = { env.navigate(Route.SignUp) },
        )
    }
    ProgressUi(state.isLoading)
}

@Composable
private fun AccountContent(user: AuthUser, strings: Strings, onEditProfile: () -> Unit, onSignOut: () -> Unit) {
    FormColumn {
        user.name?.let { Text(it, style = MaterialTheme.typography.headlineSmall) }
        Text(strings.signedInAs(user.email), style = MaterialTheme.typography.bodyLarge)
        // feature/user's screen, opened by route: the features don't depend on each other.
        Button(onClick = onEditProfile, modifier = Modifier.fillMaxWidth()) { Text(strings.editProfile) }
        OutlinedButton(onClick = onSignOut, modifier = Modifier.fillMaxWidth()) { Text(strings.signOut) }
    }
}

@Composable
fun SignInContent(
    state: SignInState,
    strings: Strings,
    onEvent: (SignInEvents) -> Unit,
    onForgotPassword: () -> Unit,
    onCreateAccount: () -> Unit,
) {
    FormColumn {
        Text(strings.signIn, style = MaterialTheme.typography.headlineMedium)
        FormTextField(
            value = state.email,
            onValueChange = { onEvent(SignInEvents.EmailChanged(it)) },
            label = strings.email,
            keyboardType = KeyboardType.Email,
            error = strings.fieldMessage(AuthField.Email).takeIf { state.error.on(AuthField.Email) },
        )
        PasswordTextField(
            value = state.password,
            onValueChange = { onEvent(SignInEvents.PasswordChanged(it)) },
            error = strings.fieldMessage(AuthField.Password).takeIf { state.error.on(AuthField.Password) },
            onDone = { onEvent(SignInEvents.Submit) },
        )
        FormErrorText(state.error.general?.let(strings::authMessage))
        Button(
            onClick = { onEvent(SignInEvents.Submit) },
            enabled = !state.isLoading,
            modifier = Modifier.fillMaxWidth(),
        ) { Text(strings.signIn) }
        TextButton(onClick = onForgotPassword, modifier = Modifier.fillMaxWidth()) { Text(strings.forgotPassword) }
        if (state.canSignUp) {
            TextButton(onClick = onCreateAccount, modifier = Modifier.fillMaxWidth()) { Text(strings.noAccountYet) }
        }
        if (state.providers.isNotEmpty()) {
            OrDivider(strings.orDivider)
            state.providers.forEach { provider ->
                OutlinedButton(
                    onClick = { onEvent(SignInEvents.SignInWith(provider)) },
                    enabled = !state.isLoading,
                    modifier = Modifier.fillMaxWidth(),
                ) { Text(provider.label(strings)) }
            }
        }
    }
}

@Composable
private fun OrDivider(text: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        HorizontalDivider(Modifier.weight(1f))
        Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        HorizontalDivider(Modifier.weight(1f))
    }
}

private fun SocialProvider.label(strings: Strings) = when (this) {
    SocialProvider.Google -> strings.continueWithGoogle
    SocialProvider.Apple -> strings.continueWithApple
}
