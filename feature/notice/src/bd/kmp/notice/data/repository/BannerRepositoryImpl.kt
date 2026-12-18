package bd.kmp.notice.data.repository

import bd.kmp.network.ApiEnvelope
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.appJson
import bd.kmp.network.cache.CachedRead
import bd.kmp.network.cache.ResponseCache
import bd.kmp.network.requireData
import bd.kmp.network.safeApiCall
import bd.kmp.notice.data.api.BannerApi
import bd.kmp.notice.data.dto.BannersDto
import bd.kmp.notice.data.mapper.toDomainOrNull
import bd.kmp.notice.domain.model.Banner
import bd.kmp.notice.domain.model.BannerPlacement
import bd.kmp.notice.domain.repository.BannerRepository
import kotlin.time.Clock

/**
 * Banners saved per placement (and platform and language), so the slot fills
 * at once and offline. Saved ones older than a day aren't shown: an offer may
 * have ended, and banners carry no end date in the app.
 */
class BannerRepositoryImpl(
    private val api: BannerApi,
    private val cache: ResponseCache,
    private val nowMillis: () -> Long = { Clock.System.now().toEpochMilliseconds() },
) : BannerRepository {

    private fun read(placement: BannerPlacement) = CachedRead(
        cache = cache,
        key = { api.cacheKey(placement.apiValue) },
        decode = { body ->
            appJson.decodeFromString<ApiEnvelope<BannersDto>>(body).requireData().items
                .mapNotNull { it.toDomainOrNull() }
                .filter { it.placement == placement }
        },
        maxAgeMillis = MAX_SAVED_AGE_MILLIS,
        now = nowMillis,
    )

    override fun saved(placement: BannerPlacement): List<Banner>? = read(placement).saved()?.data

    override suspend fun banners(placement: BannerPlacement): ResultNet<List<Banner>, NetworkError> =
        read(placement).refresh { etag -> api.banners(placement.apiValue, etag) }

    /** A 404 means the banner ended meanwhile; the click doesn't matter then. */
    override suspend fun click(id: String) {
        safeApiCall { api.click(id) }
    }

    companion object {
        const val MAX_SAVED_AGE_MILLIS = 24 * 60 * 60 * 1000L
    }
}
