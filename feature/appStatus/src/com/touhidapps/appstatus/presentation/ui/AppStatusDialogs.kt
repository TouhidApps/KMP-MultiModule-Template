package com.touhidapps.appstatus.presentation.ui

import androidx.compose.runtime.Composable
import com.touhidapps.appstatus.domain.model.AppAlert
import com.touhidapps.appstatus.presentation.AppStatusEvents
import com.touhidapps.ui.LocalizationManager
import com.touhidapps.ui.customUI.MyAlertDialog

/** Force update, soft update or upcoming maintenance. Admin texts win over ours. */
@Composable
internal fun AppStatusDialog(alert: AppAlert, onEvent: (AppStatusEvents) -> Unit) {
    val strings = LocalizationManager.strings
    when (alert) {
        is AppAlert.ForceUpdate -> MyAlertDialog(
            title = alert.info.customTitle ?: strings.updateRequiredTitle,
            desc = alert.info.customMessage ?: strings.updateRequiredMessage,
            okText = strings.updateNow,
            cancelText = null,
            dismissible = false,
            onDismiss = {},
            onOk = { onEvent(AppStatusEvents.OnUpdateClicked) },
        )

        is AppAlert.SoftUpdate -> MyAlertDialog(
            title = alert.info.customTitle ?: strings.updateAvailableTitle,
            desc = alert.info.customMessage ?: strings.updateAvailableMessage(alert.info.latestVersion),
            okText = strings.updateNow,
            cancelText = strings.later,
            onDismiss = { onEvent(AppStatusEvents.OnLaterClicked) },
            onOk = { onEvent(AppStatusEvents.OnUpdateClicked) },
        )

        is AppAlert.MaintenanceUpcoming -> MyAlertDialog(
            title = alert.info.customTitle ?: strings.maintenanceUpcomingTitle,
            desc = alert.info.customMessage ?: strings.maintenanceUpcomingMessage(
                start = alert.info.startsAt.toDisplayTime(),
                end = alert.info.endsAt?.toDisplayTime(),
            ),
            okText = strings.ok,
            cancelText = null,
            onDismiss = { onEvent(AppStatusEvents.OnNoticeDismissed) },
            onOk = { onEvent(AppStatusEvents.OnNoticeDismissed) },
        )

        is AppAlert.MaintenanceActive, AppAlert.None -> Unit
    }
}
