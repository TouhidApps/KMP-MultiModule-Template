package bd.kmp.appstatus.presentation.ui

import bd.kmp.ui.dialog.InfoDialog
import bd.kmp.ui.dialog.ConfirmDialog
import androidx.compose.runtime.Composable
import bd.kmp.appstatus.domain.model.AppAlert
import bd.kmp.appstatus.presentation.AppStatusEvents
import bd.kmp.ui.LocalizationManager

/** Force update, soft update or upcoming maintenance. Admin texts win over ours. */
@Composable
internal fun AppStatusDialog(alert: AppAlert, onEvent: (AppStatusEvents) -> Unit) {
    val strings = LocalizationManager.strings
    when (alert) {
        is AppAlert.ForceUpdate -> ConfirmDialog(
            title = alert.info.customTitle ?: strings.updateRequiredTitle,
            message = alert.info.customMessage ?: strings.updateRequiredMessage,
            confirmText = strings.updateNow,
            dismissText = null,
            dismissible = false,
            onDismiss = {},
            onConfirm = { onEvent(AppStatusEvents.OnUpdateClicked) },
        )

        is AppAlert.SoftUpdate -> ConfirmDialog(
            title = alert.info.customTitle ?: strings.updateAvailableTitle,
            message = alert.info.customMessage ?: strings.updateAvailableMessage(alert.info.latestVersion),
            confirmText = strings.updateNow,
            dismissText = strings.later,
            onDismiss = { onEvent(AppStatusEvents.OnLaterClicked) },
            onConfirm = { onEvent(AppStatusEvents.OnUpdateClicked) },
        )

        is AppAlert.MaintenanceUpcoming -> InfoDialog(
            title = alert.info.customTitle ?: strings.maintenanceUpcomingTitle,
            message = alert.info.customMessage ?: strings.maintenanceUpcomingMessage(
                start = alert.info.startsAt.toDisplayTime(),
                end = alert.info.endsAt?.toDisplayTime(),
            ),
            onDismiss = { onEvent(AppStatusEvents.OnNoticeDismissed) },
        )

        is AppAlert.MaintenanceActive, AppAlert.None -> Unit
    }
}
