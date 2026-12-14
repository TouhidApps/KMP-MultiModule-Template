package com.touhidapps.appstatus.domain.model

import kotlin.time.Instant

enum class UpdateType { NONE, SOFT, FORCE }

enum class MaintenancePhase { UPCOMING, ACTIVE }

data class UpdateInfo(
    val type: UpdateType,
    val latestVersion: String,
    val latestBuild: Int,
    /** Always https; checked by the mapper. */
    val storeUrl: String,
    val remindAfterHours: Int,
    /** Admin overrides in the user's language; null means use our Strings. */
    val customTitle: String?,
    val customMessage: String?,
) {
    companion object {
        val None = UpdateInfo(UpdateType.NONE, "", 0, "", 24, null, null)
    }
}

data class MaintenanceInfo(
    val id: String,
    val phase: MaintenancePhase,
    val startsAt: Instant,
    val endsAt: Instant?,
    val customTitle: String?,
    val customMessage: String?,
)

data class AppStatus(
    val update: UpdateInfo,
    val maintenance: MaintenanceInfo?,
    val checkedAt: Instant,
)

/** The one alert to show. Only one is shown at a time. */
sealed interface AppAlert {
    data object None : AppAlert
    data class MaintenanceActive(val info: MaintenanceInfo) : AppAlert
    data class MaintenanceUpcoming(val info: MaintenanceInfo) : AppAlert
    data class ForceUpdate(val info: UpdateInfo) : AppAlert
    data class SoftUpdate(val info: UpdateInfo) : AppAlert
}

/** "Later" on a soft update: hidden for [build] until [until]. A newer build shows it again. */
data class SoftUpdateSnooze(val build: Int, val until: Instant)
