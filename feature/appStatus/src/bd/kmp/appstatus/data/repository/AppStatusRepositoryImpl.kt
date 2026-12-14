package bd.kmp.appstatus.data.repository

import bd.kmp.appstatus.data.mapper.toDomain
import bd.kmp.appstatus.data.source.AppStatusApi
import bd.kmp.appstatus.domain.model.AppStatus
import bd.kmp.appstatus.domain.model.UpdateType
import bd.kmp.appstatus.domain.repository.AppStatusLocalStore
import bd.kmp.appstatus.domain.repository.AppStatusRepository
import bd.kmp.common.env.AppEnvironment
import bd.kmp.common.platform.AppPlatform
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.requireData
import bd.kmp.network.safeApiCall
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
