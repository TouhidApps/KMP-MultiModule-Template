package bd.kmp.notice.data.api

import bd.kmp.network.cache.HttpFetch
import bd.kmp.network.cache.fetch
import io.ktor.client.HttpClient
import io.ktor.client.request.parameter
import io.ktor.client.request.post
import io.ktor.http.encodeURLPathPart

/** Relative (no leading "/") so a UAT build keeps its /uat/ prefix. */
internal object NoticeUrls {
    const val NOTICES = "api/v1/notices"
    const val BANNERS = "api/v1/banners"
    fun bannerClicks(id: String) = "$BANNERS/${id.encodeURLPathPart()}/clicks"
}

interface NoticeApi {
    /** The envelope as text, or `304` when [etag] is still current. */
    suspend fun notices(etag: String?): HttpFetch

    /** What the saved answer is filed under: it changes with the platform and language. */
    fun cacheKey(): String
}

interface BannerApi {
    /** The envelope as text, or `304` when [etag] is still current. */
    suspend fun banners(placement: String, etag: String?): HttpFetch

    /** What the saved answer is filed under: it changes with the placement, platform and language. */
    fun cacheKey(placement: String): String

    suspend fun click(id: String)
}

/** [platform] is the backend's name for this platform; [language] the app's language code. */
class NoticeApiImpl(
    private val client: HttpClient,
    private val platform: String,
    private val language: () -> String,
) : NoticeApi {
    override suspend fun notices(etag: String?): HttpFetch =
        client.fetch(NoticeUrls.NOTICES, etag) {
            parameter("platform", platform)
            parameter("locale", language())
        }

    override fun cacheKey(): String = "notices:$platform:${language()}"
}

class BannerApiImpl(
    private val client: HttpClient,
    private val platform: String,
    private val language: () -> String,
) : BannerApi {
    override suspend fun banners(placement: String, etag: String?): HttpFetch =
        client.fetch(NoticeUrls.BANNERS, etag) {
            parameter("platform", platform)
            parameter("placement", placement)
            parameter("locale", language())
        }

    override fun cacheKey(placement: String): String = "banners:$platform:$placement:${language()}"

    override suspend fun click(id: String) {
        client.post(NoticeUrls.bannerClicks(id))
    }
}
