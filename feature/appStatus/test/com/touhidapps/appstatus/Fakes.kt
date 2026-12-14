package com.touhidapps.appstatus

import com.touhidapps.appstatus.domain.model.AppStatus
import com.touhidapps.appstatus.domain.model.MaintenanceInfo
import com.touhidapps.appstatus.domain.model.MaintenancePhase
import com.touhidapps.appstatus.domain.model.SoftUpdateSnooze
import com.touhidapps.appstatus.domain.model.UpdateInfo
import com.touhidapps.appstatus.domain.model.UpdateType
import com.touhidapps.appstatus.domain.repository.AppStatusLocalStore
import com.touhidapps.appstatus.domain.repository.AppStatusRepository
import com.touhidapps.common.env.AppEnvironment
import com.touhidapps.common.env.EnvName
import com.touhidapps.network.NetworkError
import com.touhidapps.network.ResultNet
import kotlin.time.Clock
import kotlin.time.Duration
import kotlin.time.Instant

val T0: Instant = Instant.parse("2026-11-02T19:00:00Z")

class FakeClock(var now: Instant = T0) : Clock {
    override fun now(): Instant = now
    fun advance(by: Duration) {
        now += by
    }
}

class FakeLocalStore : AppStatusLocalStore {
    var status: AppStatus? = null
    var savedSnooze: SoftUpdateSnooze? = null
    val dismissed = mutableSetOf<String>()

    override suspend fun cachedStatus() = status
    override suspend fun saveStatus(status: AppStatus) {
        this.status = status
    }
    override suspend fun snooze() = savedSnooze
    override suspend fun saveSnooze(snooze: SoftUpdateSnooze) {
        savedSnooze = snooze
    }
    override suspend fun dismissedNoticeIds(): Set<String> = dismissed
    override suspend fun dismissNotice(id: String) {
        dismissed += id
    }
}

class FakeAppStatusRepository(
    var result: ResultNet<AppStatus, NetworkError> = ResultNet.Success(status()),
) : AppStatusRepository {
    var checks = 0
        private set

    override suspend fun check(): ResultNet<AppStatus, NetworkError> {
        checks++
        return result
    }
}

fun update(
    type: UpdateType,
    latestBuild: Int = 15,
    remindAfterHours: Int = 24,
) = UpdateInfo(
    type = type,
    latestVersion = "1.2.0",
    latestBuild = latestBuild,
    storeUrl = "https://store.test/app",
    remindAfterHours = remindAfterHours,
    customTitle = null,
    customMessage = null,
)

fun maintenance(
    phase: MaintenancePhase,
    id: String = "w1",
    startsAt: Instant = T0,
    endsAt: Instant? = null,
) = MaintenanceInfo(
    id = id,
    phase = phase,
    startsAt = startsAt,
    endsAt = endsAt,
    customTitle = null,
    customMessage = null,
)

fun status(
    update: UpdateInfo = UpdateInfo.None,
    maintenance: MaintenanceInfo? = null,
    checkedAt: Instant = T0,
) = AppStatus(update = update, maintenance = maintenance, checkedAt = checkedAt)

fun testEnvironment() = AppEnvironment(
    name = EnvName.UAT,
    baseUrl = "https://test.local/uat/",
    webUrl = "https://test.local/uat/",
    isDebug = false,
    versionName = "1.1.1",
    versionCode = 12,
    supabaseUrl = null,
    supabasePublishableKey = null,
)
