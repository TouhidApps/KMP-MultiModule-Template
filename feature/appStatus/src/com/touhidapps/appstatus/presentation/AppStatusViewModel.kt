package com.touhidapps.appstatus.presentation

import androidx.lifecycle.viewModelScope
import com.touhidapps.appstatus.domain.model.AppAlert
import com.touhidapps.appstatus.domain.model.AppStatus
import com.touhidapps.appstatus.domain.model.MaintenancePhase
import com.touhidapps.appstatus.domain.model.SoftUpdateSnooze
import com.touhidapps.appstatus.domain.repository.AppStatusLocalStore
import com.touhidapps.appstatus.domain.usecase.CheckAppStatusUseCase
import com.touhidapps.appstatus.domain.usecase.ResolveAlert
import com.touhidapps.common.base.BaseViewModel
import com.touhidapps.network.MaintenanceSignal
import com.touhidapps.network.ResultNet
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlin.time.Clock
import kotlin.time.Duration.Companion.hours
import kotlin.time.Duration.Companion.minutes
import kotlin.time.Instant

private val RESUME_CHECK_INTERVAL = 5.minutes

/**
 * Checks the admin-controlled app status and decides which alert to show.
 * A failed check never shows an error and never hides a visible alert.
 */
class AppStatusViewModel(
    private val checkAppStatus: CheckAppStatusUseCase,
    private val resolveAlert: ResolveAlert,
    private val store: AppStatusLocalStore,
    maintenanceSignal: MaintenanceSignal,
    private val clock: Clock,
) : BaseViewModel(), AppStatusContract {

    private val _state = MutableStateFlow(AppStatusState())
    override val state: StateFlow<AppStatusState> = _state.asStateFlow()

    private val _actions = Channel<AppStatusActions>(Channel.BUFFERED)
    override val actions: Flow<AppStatusActions> = _actions.receiveAsFlow()

    private var hasStarted = false
    private var lastCheckAt: Instant? = null
    private var lastStatus: AppStatus? = null
    private var scheduledCheck: Job? = null

    init {
        // Any API call that answered "under maintenance" asks for a fresh check,
        // so the screen shows the server's end time and texts.
        viewModelScope.launch { maintenanceSignal.events.collect { check() } }
    }

    override fun onEvent(event: AppStatusEvents) {
        when (event) {
            AppStatusEvents.OnAppStarted -> if (!hasStarted) {
                hasStarted = true
                check()
            }
            AppStatusEvents.OnAppResumed -> if (isResumeCheckDue()) check()
            AppStatusEvents.OnRetryClicked -> check()
            AppStatusEvents.OnUpdateClicked -> openStore()
            AppStatusEvents.OnLaterClicked -> snoozeSoftUpdate()
            AppStatusEvents.OnNoticeDismissed -> dismissNotice()
        }
    }

    private fun isResumeCheckDue(): Boolean {
        val last = lastCheckAt ?: return hasStarted
        return clock.now() - last >= RESUME_CHECK_INTERVAL
    }

    private fun check() {
        viewModelScope.launch {
            lastCheckAt = clock.now()
            _state.update { it.copy(isChecking = true) }
            when (val result = checkAppStatus()) {
                is ResultNet.Success -> {
                    lastStatus = result.data
                    refreshAlert()
                }
                is ResultNet.Error -> Unit // fail open: keep whatever is shown
            }
            _state.update { it.copy(isChecking = false) }
        }
    }

    private suspend fun refreshAlert() {
        val alert = resolveAlert(lastStatus, store.snooze(), store.dismissedNoticeIds(), clock.now())
        _state.update { it.copy(alert = alert) }
        scheduleNextCheck()
    }

    /**
     * Re-check when an upcoming window starts, or when an active one should
     * end. Based on the status, not the alert, so a dismissed notice still
     * switches to the maintenance screen on time.
     */
    private fun scheduleNextCheck() {
        scheduledCheck?.cancel()
        val maintenance = lastStatus?.maintenance ?: return
        val at = when (maintenance.phase) {
            MaintenancePhase.UPCOMING -> maintenance.startsAt
            MaintenancePhase.ACTIVE -> maintenance.endsAt
        } ?: return
        if (at <= clock.now()) return
        scheduledCheck = viewModelScope.launch {
            delay(at - clock.now())
            check()
        }
    }

    private fun openStore() {
        val info = when (val alert = _state.value.alert) {
            is AppAlert.ForceUpdate -> alert.info
            is AppAlert.SoftUpdate -> alert.info
            else -> return
        }
        viewModelScope.launch {
            _actions.send(AppStatusActions.OpenStore(info.storeUrl))
            // Coming back without updating shouldn't show the soft dialog again at once.
            if (_state.value.alert is AppAlert.SoftUpdate) snoozeSoftUpdate()
        }
    }

    private fun snoozeSoftUpdate() {
        val alert = _state.value.alert as? AppAlert.SoftUpdate ?: return
        viewModelScope.launch {
            val until = clock.now() + alert.info.remindAfterHours.hours
            store.saveSnooze(SoftUpdateSnooze(build = alert.info.latestBuild, until = until))
            refreshAlert()
        }
    }

    private fun dismissNotice() {
        val alert = _state.value.alert as? AppAlert.MaintenanceUpcoming ?: return
        viewModelScope.launch {
            store.dismissNotice(alert.info.id)
            refreshAlert()
        }
    }
}
