package com.touhidapps.appstatus.presentation.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalUriHandler
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.touhidapps.appstatus.domain.model.AppAlert
import com.touhidapps.appstatus.presentation.AppStatusActions
import com.touhidapps.appstatus.presentation.AppStatusContract
import com.touhidapps.appstatus.presentation.AppStatusEvents
import com.touhidapps.appstatus.presentation.AppStatusViewModel
import org.koin.compose.viewmodel.koinViewModel

/**
 * Wrap the app content in this once (App.kt). While maintenance is active
 * the content is not composed at all, so screens stop sending requests.
 */
@Composable
fun AppStatusHost(content: @Composable () -> Unit) {
    val contract: AppStatusContract = koinViewModel<AppStatusViewModel>()
    val state by contract.state.collectAsStateWithLifecycle()
    val uriHandler = LocalUriHandler.current

    LaunchedEffect(Unit) { contract.onEvent(AppStatusEvents.OnAppStarted) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { contract.onEvent(AppStatusEvents.OnAppResumed) }
    LaunchedEffect(contract) {
        contract.actions.collect { action ->
            when (action) {
                is AppStatusActions.OpenStore -> runCatching { uriHandler.openUri(action.url) }
            }
        }
    }

    when (val alert = state.alert) {
        is AppAlert.MaintenanceActive -> MaintenanceScreen(
            info = alert.info,
            isChecking = state.isChecking,
            onRetry = { contract.onEvent(AppStatusEvents.OnRetryClicked) },
        )

        else -> {
            content()
            AppStatusDialog(alert = alert, onEvent = contract::onEvent)
        }
    }
}
