package bd.kmp.appstatus.data.repository

import bd.kmp.appstatus.data.dto.AppStatusDto
import bd.kmp.appstatus.data.mapper.toDomain
import bd.kmp.appstatus.domain.model.AppStatus
import bd.kmp.appstatus.domain.model.UpdateType
import bd.kmp.appstatus.domain.repository.AppStatusLocalStore
import bd.kmp.appstatus.domain.repository.AppStatusRepository
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.appJson
import bd.kmp.network.config.AppConfigRepository
import bd.kmp.network.safeApiCall
import kotlin.time.Clock
import kotlin.time.Duration.Companion.hours
import kotlin.time.Instant

private val CACHE_MAX_AGE = 24.hours

/**
 * The status comes with remote config (`GET api/v1/app/config`), so one call
 * on start and resume refreshes switches, settings and alerts together.
 */
class AppStatusRepositoryImpl(
    private val config: AppConfigRepository,
    private val store: AppStatusLocalStore,
    private val clock: Clock,
) : AppStatusRepository {

    override suspend fun check(): ResultNet<AppStatus, NetworkError> {
        val fresh = when (val result = config.refresh()) {
            is ResultNet.Success -> safeApiCall {
                val dto = result.data.status?.let { appJson.decodeFromJsonElement(AppStatusDto.serializer(), it) }
                (dto ?: AppStatusDto()).toDomain(checkedAt = clock.now())
            }
            is ResultNet.Error -> result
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
