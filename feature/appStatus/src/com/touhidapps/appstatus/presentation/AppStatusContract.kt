package com.touhidapps.appstatus.presentation

import com.touhidapps.appstatus.domain.model.AppAlert
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

data class AppStatusState(
    val alert: AppAlert = AppAlert.None,
    val isChecking: Boolean = false,
)

sealed interface AppStatusEvents {
    data object OnAppStarted : AppStatusEvents
    data object OnAppResumed : AppStatusEvents
    data object OnRetryClicked : AppStatusEvents
    data object OnUpdateClicked : AppStatusEvents
    data object OnLaterClicked : AppStatusEvents
    data object OnNoticeDismissed : AppStatusEvents
}

sealed interface AppStatusActions {
    data class OpenStore(val url: String) : AppStatusActions
}

interface AppStatusContract {
    val state: StateFlow<AppStatusState>
    val actions: Flow<AppStatusActions>
    fun onEvent(event: AppStatusEvents)
}
