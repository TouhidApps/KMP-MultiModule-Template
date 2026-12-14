package com.touhidapps.appstatus.data.repository

import com.touhidapps.appstatus.data.mapper.toDomain
import com.touhidapps.appstatus.data.source.AppStatusApi
import com.touhidapps.appstatus.domain.model.AppStatus
import com.touhidapps.appstatus.domain.model.UpdateType
import com.touhidapps.appstatus.domain.repository.AppStatusLocalStore
import com.touhidapps.appstatus.domain.repository.AppStatusRepository
import com.touhidapps.common.env.AppEnvironment
import com.touhidapps.common.platform.AppPlatform
import com.touhidapps.network.NetworkError
import com.touhidapps.network.ResultNet
import com.touhidapps.network.requireData
import com.touhidapps.network.safeApiCall
import kotlin.time.Clock
import kotlin.time.Duration.Companion.hours
import kotlin.time.Instant

private val CACHE_MAX_AGE = 24.hours

class AppStatusRepositoryImpl(
    private val api: AppStatusApi,
    private val store: AppStatusLocalStore,
    private val env: AppEnvironment,
    private val platform: AppPlatform,
    /** The app's current language code ("en", "bn"), for admin text overrides. */
    private val locale: () -> String,
    private val clock: Clock,
) : AppStatusRepository {

    override suspend fun check(): ResultNet<AppStatus, NetworkError> {
        val fresh = safeApiCall {
            api.getStatus(platform.apiValue, env.versionCode, env.versionName, locale())
                .requireData()
                .toDomain(checkedAt = clock.now())
        }
        return when (fresh) {
            is ResultNet.Success -> fresh.also { store.saveStatus(it.data) }
            is ResultNet.Error -> store.cachedStatus()
                ?.takeIf { it.isUsableOffline(clock.now()) }
                ?.let { ResultNet.Success(it) }
                ?: fresh
        }
    }

    /** A cached force update stays until the server says otherwise; anything else expires. */
    private fun AppStatus.isUsableOffline(now: Instant) =
        update.type == UpdateType.FORCE || now - checkedAt < CACHE_MAX_AGE
}
