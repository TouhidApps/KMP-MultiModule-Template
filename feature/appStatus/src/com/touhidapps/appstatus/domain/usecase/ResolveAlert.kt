package com.touhidapps.appstatus.domain.usecase

import com.touhidapps.appstatus.domain.model.AppAlert
import com.touhidapps.appstatus.domain.model.AppStatus
import com.touhidapps.appstatus.domain.model.MaintenanceInfo
import com.touhidapps.appstatus.domain.model.MaintenancePhase
import com.touhidapps.appstatus.domain.model.SoftUpdateSnooze
import com.touhidapps.appstatus.domain.model.UpdateInfo
import com.touhidapps.appstatus.domain.model.UpdateType
import kotlin.time.Instant

/**
 * Picks the one alert to show. Priority:
 * active maintenance > force update > upcoming notice > soft update.
 */
class ResolveAlert {

    operator fun invoke(
        status: AppStatus?,
        snooze: SoftUpdateSnooze?,
        dismissedNoticeIds: Set<String>,
        now: Instant,
    ): AppAlert {
        if (status == null) return AppAlert.None
        val maintenance = status.maintenance?.takeUnless { it.hasEnded(now) }
        val update = status.update

        return when {
            maintenance?.phase == MaintenancePhase.ACTIVE -> AppAlert.MaintenanceActive(maintenance)
            update.type == UpdateType.FORCE -> AppAlert.ForceUpdate(update)
            maintenance != null && maintenance.id !in dismissedNoticeIds -> AppAlert.MaintenanceUpcoming(maintenance)
            update.type == UpdateType.SOFT && !snooze.hides(update, now) -> AppAlert.SoftUpdate(update)
            else -> AppAlert.None
        }
    }

    private fun MaintenanceInfo.hasEnded(now: Instant) = endsAt != null && now >= endsAt

    private fun SoftUpdateSnooze?.hides(update: UpdateInfo, now: Instant) =
        this != null && build >= update.latestBuild && now < until
}
