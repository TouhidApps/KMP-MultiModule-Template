package com.touhidapps.appstatus.data.mapper

import com.touhidapps.appstatus.data.dto.AppStatusDto
import com.touhidapps.appstatus.data.dto.MaintenanceDto
import com.touhidapps.appstatus.data.dto.UpdateDto
import com.touhidapps.appstatus.domain.model.AppStatus
import com.touhidapps.appstatus.domain.model.MaintenanceInfo
import com.touhidapps.appstatus.domain.model.MaintenancePhase
import com.touhidapps.appstatus.domain.model.UpdateInfo
import com.touhidapps.appstatus.domain.model.UpdateType
import kotlin.time.Instant

private const val MAX_TITLE = 60
private const val MAX_MESSAGE = 300
private const val DEFAULT_REMIND_HOURS = 24
private val REMIND_HOURS_RANGE = 1..168

fun AppStatusDto.toDomain(checkedAt: Instant) = AppStatus(
    update = update?.toDomain() ?: UpdateInfo.None,
    maintenance = maintenance?.toDomainOrNull(),
    checkedAt = checkedAt,
)

/** Bad data never blocks users: an unknown type or a missing https link means no update. */
private fun UpdateDto.toDomain(): UpdateInfo {
    val parsedType = when (type) {
        "soft" -> UpdateType.SOFT
        "force" -> UpdateType.FORCE
        else -> UpdateType.NONE
    }
    val url = storeUrl?.takeIf { it.startsWith("https://") }
    if (parsedType == UpdateType.NONE || url == null) return UpdateInfo.None

    return UpdateInfo(
        type = parsedType,
        latestVersion = latestVersion.orEmpty(),
        latestBuild = latestBuild ?: 0,
        storeUrl = url,
        remindAfterHours = (remindAfterHours ?: DEFAULT_REMIND_HOURS).coerceIn(REMIND_HOURS_RANGE),
        customTitle = title.cleanText(MAX_TITLE),
        customMessage = message.cleanText(MAX_MESSAGE),
    )
}

private fun MaintenanceDto.toDomainOrNull(): MaintenanceInfo? {
    val id = id?.takeIf { it.isNotBlank() } ?: return null
    val phase = when (phase) {
        "upcoming" -> MaintenancePhase.UPCOMING
        "active" -> MaintenancePhase.ACTIVE
        else -> return null
    }
    val startsAt = startsAt.toInstantOrNull() ?: return null
    return MaintenanceInfo(
        id = id,
        phase = phase,
        startsAt = startsAt,
        endsAt = endsAt.toInstantOrNull(),
        customTitle = title.cleanText(MAX_TITLE),
        customMessage = message.cleanText(MAX_MESSAGE),
    )
}

/** Plain text only: trimmed, cut to [max], blank becomes null. */
private fun String?.cleanText(max: Int): String? = this?.trim()?.take(max)?.takeIf { it.isNotEmpty() }

private fun String?.toInstantOrNull(): Instant? = this?.let { runCatching { Instant.parse(it) }.getOrNull() }
