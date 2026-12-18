package bd.kmp.app

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.tooling.preview.Preview
import bd.kmp.appstatus.presentation.ui.AppStatusHost
import bd.kmp.auth.presentation.session.SessionEndedHost
import bd.kmp.common.env.AppEnvironment
import bd.kmp.feature.alertwelcome.WelcomeAlert
import bd.kmp.feature.alertwelcome.WelcomeAlertViewModel
import bd.kmp.language.domain.usecase.GetLanguageUseCase
import bd.kmp.network.device.DeviceRegistration
import bd.kmp.notification.presentation.PushTapHost
import bd.kmp.notification.presentation.badge.NotificationBell
import bd.kmp.ui.LocalizationManager
import bd.kmp.ui.env.LocalAppEnvironment
import bd.kmp.ui.nav.MainNavigation
import bd.kmp.ui.theme.AppTheme
import org.jetbrains.compose.reload.DevelopmentEntryPoint
import org.koin.compose.koinInject
import org.koin.compose.viewmodel.koinViewModel

@Composable
@Preview
@DevelopmentEntryPoint
fun App() {
    val environment: AppEnvironment = koinInject()
    val getLanguage: GetLanguageUseCase = koinInject()

    val deviceRegistration: DeviceRegistration = koinInject()

    // Restore the language the user picked last time, then check in with it.
    LaunchedEffect(Unit) {
        LocalizationManager.updateLanguage(getLanguage())
        deviceRegistration.start()
    }

    CompositionLocalProvider(LocalAppEnvironment provides environment) {
        AppTheme {
            // Maintenance and update alerts sit above everything; while
            // maintenance is active the navigation isn't composed at all.
            AppStatusHost {
                // SessionEndedHost offers sign-in when the server ends the session.
                MainNavigation(
                    appEntryProvider(),
                    overlay = {
                        SessionEndedHost()
                        // Opens what a push tapped in the tray points at.
                        PushTapHost()
                    },
                    topBarActions = { NotificationBell() },
                )
                WelcomeAlert(viewModel = koinViewModel<WelcomeAlertViewModel>())
            }
        }
    }
}
