package com.touhidapps.appstatus.data.local

import com.touhidapps.appstatus.domain.model.AppStatus
import com.touhidapps.appstatus.domain.model.MaintenanceInfo
import com.touhidapps.appstatus.domain.model.MaintenancePhase
import com.touhidapps.appstatus.domain.model.SoftUpdateSnooze
import com.touhidapps.appstatus.domain.model.UpdateInfo
import com.touhidapps.appstatus.domain.model.UpdateType
import com.touhidapps.appstatus.domain.repository.AppStatusLocalStore
import com.touhidapps.kmp.core.preferences.KeyValueStore
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlin.time.Instant

private const val KEY_STATUS = "app_status.cached"
private const val KEY_SNOOZE = "app_status.snooze"
private const val KEY_DISMISSED = "app_status.dismissed_notices"
private const val MAX_DISMISSED_IDS = 20

class AppStatusLocalStoreImpl(private val store: KeyValueStore) : AppStatusLocalStore {

    private val json = Json { ignoreUnknownKeys = true }

    override suspend fun cachedStatus(): AppStatus? =
        store.getString(KEY_STATUS)?.let { runCatching { json.decodeFromString<CachedStatus>(it).toDomain() }.getOrNull() }

    override suspend fun saveStatus(status: AppStatus) =
        store.putString(KEY_STATUS, json.encodeToString(CachedStatus.from(status)))

    override suspend fun snooze(): SoftUpdateSnooze? =
        store.getString(KEY_SNOOZE)?.let { runCatching { json.decodeFromString<CachedSnooze>(it).toDomain() }.getOrNull() }

    override suspend fun saveSnooze(snooze: SoftUpdateSnooze) =
        store.putString(KEY_SNOOZE, json.encodeToString(CachedSnooze(snooze.build, snooze.until.toString())))

    override suspend fun dismissedNoticeIds(): Set<String> =
        store.getString(KEY_DISMISSED)?.split(',')?.filter { it.isNotBlank() }?.toSet().orEmpty()

    override suspend fun dismissNotice(id: String) {
        val ids = (dismissedNoticeIds() + id).toList().takeLast(MAX_DISMISSED_IDS)
        store.putString(KEY_DISMISSED, ids.joinToString(","))
    }
}

@Serializable
private data class CachedSnooze(val build: Int, val until: String) {
    fun toDomain() = SoftUpdateSnooze(build, Instant.parse(until))
}

@Serializable
private data class CachedStatus(
    val updateType: String,
    val latestVersion: String,
    val latestBuild: Int,
    val storeUrl: String,
    val remindAfterHours: Int,
    val updateTitle: String? = null,
    val updateMessage: String? = null,
    val maintenanceId: String? = null,
    val maintenancePhase: String? = null,
    val startsAt: String? = null,
    val endsAt: String? = null,
    val maintenanceTitle: String? = null,
    val maintenanceMessage: String? = null,
    val checkedAt: String,
) {
    fun toDomain() = AppStatus(
        update = UpdateInfo(
            type = UpdateType.valueOf(updateType),
            latestVersion = latestVersion,
            latestBuild = latestBuild,
            storeUrl = storeUrl,
            remindAfterHours = remindAfterHours,
            customTitle = updateTitle,
            customMessage = updateMessage,
        ),
        maintenance = if (maintenanceId != null && maintenancePhase != null && startsAt != null) {
            MaintenanceInfo(
                id = maintenanceId,
                phase = MaintenancePhase.valueOf(maintenancePhase),
                startsAt = Instant.parse(startsAt),
                endsAt = endsAt?.let(Instant::parse),
                customTitle = maintenanceTitle,
                customMessage = maintenanceMessage,
            )
        } else {
            null
        },
        checkedAt = Instant.parse(checkedAt),
    )

    companion object {
        fun from(status: AppStatus) = CachedStatus(
            updateType = status.update.type.name,
            latestVersion = status.update.latestVersion,
            latestBuild = status.update.latestBuild,
            storeUrl = status.update.storeUrl,
            remindAfterHours = status.update.remindAfterHours,
            updateTitle = status.update.customTitle,
            updateMessage = status.update.customMessage,
            maintenanceId = status.maintenance?.id,
            maintenancePhase = status.maintenance?.phase?.name,
            startsAt = status.maintenance?.startsAt?.toString(),
            endsAt = status.maintenance?.endsAt?.toString(),
            maintenanceTitle = status.maintenance?.customTitle,
            maintenanceMessage = status.maintenance?.customMessage,
            checkedAt = status.checkedAt.toString(),
        )
    }
}
