package bd.kmp.notice.data.mapper

import bd.kmp.notice.data.dto.BannerDto
import bd.kmp.notice.data.dto.NoticeDto
import bd.kmp.notice.domain.model.Banner
import bd.kmp.notice.domain.model.BannerLink
import bd.kmp.notice.domain.model.BannerPlacement
import bd.kmp.notice.domain.model.Notice
import bd.kmp.notice.domain.model.NoticeSeverity
import kotlin.time.Instant

private const val MAX_URL_LENGTH = 500
private val SCREEN_PATH = Regex("^[a-z0-9][a-z0-9_/-]{0,99}$")

/** Null when the notice has no id or title. */
fun NoticeDto.toDomainOrNull(): Notice? {
    val id = id?.takeIf { it.isNotBlank() } ?: return null
    val title = title?.takeIf { it.isNotBlank() } ?: return null
    return Notice(
        id = id,
        severity = NoticeSeverity.entries.firstOrNull { it.apiValue == severity } ?: NoticeSeverity.Info,
        dismissible = dismissible,
        title = title,
        bodyMd = bodyMd.orEmpty(),
        imageUrl = imageUrl?.takeIf(::isSafeHttps),
        startsAt = startsAt?.let(::instantOrNull),
        endsAt = endsAt?.let(::instantOrNull),
    )
}

/** Null when the banner can't be shown: no id, an unknown place or no `https` picture. */
fun BannerDto.toDomainOrNull(): Banner? {
    val id = id?.takeIf { it.isNotBlank() } ?: return null
    val placement = BannerPlacement.entries.firstOrNull { it.apiValue == placement } ?: return null
    val image = imageUrl?.takeIf(::isSafeHttps) ?: return null
    return Banner(id, placement, title.orEmpty(), image, link())
}

/** An unsafe or unknown link leaves the banner without one. */
private fun BannerDto.link(): BannerLink? {
    val target = link ?: return null
    return when (linkType) {
        "web" -> BannerLink.Web(target).takeIf { isSafeHttps(target) }
        "screen" -> BannerLink.Screen(target).takeIf { SCREEN_PATH.matches(target) && ".." !in target }
        else -> null
    }
}

/** `https://`, short, no spaces or control characters, and no `user@` before the host. */
internal fun isSafeHttps(url: String): Boolean {
    if (url.length > MAX_URL_LENGTH || !url.startsWith("https://")) return false
    if (url.any { it.isWhitespace() || it.isISOControl() }) return false
    val authority = url.removePrefix("https://").substringBefore('/').substringBefore('?').substringBefore('#')
    return authority.isNotEmpty() && '@' !in authority
}

private fun instantOrNull(text: String): Instant? = runCatching { Instant.parse(text) }.getOrNull()
