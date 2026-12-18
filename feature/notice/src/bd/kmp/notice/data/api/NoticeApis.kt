package bd.kmp.notice.data.api

import bd.kmp.network.ApiEnvelope
import bd.kmp.notice.data.dto.BannersDto
import bd.kmp.notice.data.dto.NoticesDto
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.get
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
    suspend fun notices(): ApiEnvelope<NoticesDto>
}

interface BannerApi {
    suspend fun banners(placement: String): ApiEnvelope<BannersDto>
    suspend fun click(id: String)
}

/** [platform] is the backend's name for this platform; [language] the app's language code. */
class NoticeApiImpl(
    private val client: HttpClient,
    private val platform: String,
    private val language: () -> String,
) : NoticeApi {
    override suspend fun notices(): ApiEnvelope<NoticesDto> =
        client.get(NoticeUrls.NOTICES) {
            parameter("platform", platform)
            parameter("locale", language())
        }.body()
}

class BannerApiImpl(
    private val client: HttpClient,
    private val platform: String,
    private val language: () -> String,
) : BannerApi {
    override suspend fun banners(placement: String): ApiEnvelope<BannersDto> =
        client.get(NoticeUrls.BANNERS) {
            parameter("platform", platform)
            parameter("placement", placement)
            parameter("locale", language())
        }.body()

    override suspend fun click(id: String) {
        client.post(NoticeUrls.bannerClicks(id))
    }
}
