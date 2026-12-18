package bd.kmp.notice.data.repository

import bd.kmp.network.ApiEnvelope
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.appJson
import bd.kmp.network.cache.CachedRead
import bd.kmp.network.cache.ResponseCache
import bd.kmp.network.requireData
import bd.kmp.notice.data.api.NoticeApi
import bd.kmp.notice.data.dto.NoticesDto
import bd.kmp.notice.data.mapper.toDomainOrNull
import bd.kmp.notice.domain.model.Notice
import bd.kmp.notice.domain.repository.NoticeRepository
import kotlin.time.Clock
import kotlin.time.Instant

/**
 * One instance for the app: the list, the home card and a notice's page
 * share the last answer. It is also saved (per platform and language), so
 * notices show at once and offline; saved ones that ended meanwhile are left out.
 */
class NoticeRepositoryImpl(
    private val api: NoticeApi,
    cache: ResponseCache,
    private val now: () -> Instant = { Clock.System.now() },
) : NoticeRepository {

    private val read = CachedRead(
        cache = cache,
        key = api::cacheKey,
        decode = { body ->
            appJson.decodeFromString<ApiEnvelope<NoticesDto>>(body).requireData().items.mapNotNull { it.toDomainOrNull() }
        },
        now = { now().toEpochMilliseconds() },
    )

    private var last: List<Notice> = emptyList()

    override fun saved(): List<Notice>? = read.saved()?.data?.filter { it.isLive(now()) }

    override suspend fun notices(): ResultNet<List<Notice>, NetworkError> =
        read.refresh(api::notices).also { if (it is ResultNet.Success) last = it.data }

    override fun cached(id: String): Notice? =
        last.ifEmpty { saved().orEmpty() }.firstOrNull { it.id == id && it.isLive(now()) }

    private fun Notice.isLive(at: Instant): Boolean =
        (startsAt == null || startsAt <= at) && (endsAt == null || endsAt > at)
}
