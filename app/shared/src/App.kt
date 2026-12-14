package com.touhidapps.kmp

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.tooling.preview.Preview
import com.touhidapps.appstatus.presentation.ui.AppStatusHost
import com.touhidapps.common.env.AppEnvironment
import com.touhidapps.kmp.feature.alertwelcome.WelcomeAlert
import com.touhidapps.kmp.feature.alertwelcome.WelcomeAlertViewModel
import com.touhidapps.language.domain.usecase.GetLanguageUseCase
import com.touhidapps.ui.LocalizationManager
import com.touhidapps.ui.env.LocalAppEnvironment
import com.touhidapps.ui.nav.MainNavigation
import com.touhidapps.ui.theme.AppTheme
import org.jetbrains.compose.reload.DevelopmentEntryPoint
import org.koin.compose.koinInject
import org.koin.compose.viewmodel.koinViewModel

@Composable
@Preview
@DevelopmentEntryPoint
fun App() {
    val environment: AppEnvironment = koinInject()
    val getLanguage: GetLanguageUseCase = koinInject()

    // Restore the language the user picked last time.
    LaunchedEffect(Unit) {
        LocalizationManager.updateLanguage(getLanguage())
    }

    CompositionLocalProvider(LocalAppEnvironment provides environment) {
        AppTheme {
            // Maintenance and update alerts sit above everything; while
            // maintenance is active the navigation isn't composed at all.
            AppStatusHost {
                MainNavigation(appEntryProvider())
                WelcomeAlert(viewModel = koinViewModel<WelcomeAlertViewModel>())
            }
        }
    }
}
