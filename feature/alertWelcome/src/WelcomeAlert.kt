package bd.kmp.feature.alertwelcome

import bd.kmp.ui.dialog.ConfirmDialog
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.ui.LocalizationManager

/**
 * Drop this next to your app content; it renders nothing once the user has
 * dismissed it. [onGetStarted] runs before the dialog closes, for apps that
 * want to jump straight into onboarding.
 */
@Composable
fun WelcomeAlert(
    viewModel: WelcomeAlertViewModel,
    title: String = LocalizationManager.strings.welcomeTitle,
    message: String = LocalizationManager.strings.welcomeMessage,
    onGetStarted: () -> Unit = {},
) {
    val visible by viewModel.visible.collectAsStateWithLifecycle()
    if (!visible) return

    // A tap outside only closes it; the button also runs onGetStarted.
    ConfirmDialog(
        title = title,
        message = message,
        confirmText = LocalizationManager.strings.getStarted,
        dismissText = null,
        onConfirm = {
            onGetStarted()
            viewModel.dismiss()
        },
        onDismiss = viewModel::dismiss,
    )
}
