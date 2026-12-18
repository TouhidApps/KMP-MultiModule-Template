package bd.kmp.notice.data.dto

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class NoticesDto(@SerialName("items") val items: List<NoticeDto> = emptyList())

/** `bodyHtml`, `locale` and `fallback` also come; the app renders `bodyMd`. */
@Serializable
data class NoticeDto(
    @SerialName("id") val id: String? = null,
    @SerialName("severity") val severity: String? = null,
    @SerialName("dismissible") val dismissible: Boolean = true,
    @SerialName("title") val title: String? = null,
    @SerialName("bodyMd") val bodyMd: String? = null,
    @SerialName("imageUrl") val imageUrl: String? = null,
    @SerialName("startsAt") val startsAt: String? = null,
    @SerialName("endsAt") val endsAt: String? = null,
)

@Serializable
data class BannersDto(@SerialName("items") val items: List<BannerDto> = emptyList())

@Serializable
data class BannerDto(
    @SerialName("id") val id: String? = null,
    @SerialName("placement") val placement: String? = null,
    /** The alt text. */
    @SerialName("title") val title: String? = null,
    @SerialName("imageUrl") val imageUrl: String? = null,
    /** `web`, `screen` or null. */
    @SerialName("linkType") val linkType: String? = null,
    @SerialName("link") val link: String? = null,
)
