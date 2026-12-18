package bd.kmp.notice

import bd.kmp.notice.data.dto.BannerDto
import bd.kmp.notice.data.dto.NoticeDto
import bd.kmp.notice.data.mapper.toDomainOrNull
import bd.kmp.notice.domain.model.BannerLink
import bd.kmp.notice.domain.model.BannerPlacement
import bd.kmp.notice.domain.model.NoticeSeverity
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.time.Instant

class NoticeMappersTest {

    private val dto = NoticeDto(
        id = "n1",
        severity = "critical",
        dismissible = false,
        title = "Payments are slow",
        bodyMd = "We are **on it**.",
        imageUrl = "https://cdn.example.com/a.png",
        startsAt = "2026-12-19T03:40:00Z",
        endsAt = "2026-12-19T10:40:00Z",
    )

    @Test
    fun mapsANotice() {
        val notice = dto.toDomainOrNull()!!
        assertEquals(NoticeSeverity.Critical, notice.severity)
        assertEquals(false, notice.dismissible)
        assertEquals("We are **on it**.", notice.bodyMd)
        assertEquals(Instant.parse("2026-12-19T03:40:00Z"), notice.startsAt)
        assertEquals("https://cdn.example.com/a.png", notice.imageUrl)
    }

    @Test
    fun anUnknownSeverityIsInfoAndBadValuesAreDropped() {
        val notice = dto.copy(severity = "urgent", imageUrl = "http://cdn.example.com/a.png", endsAt = "soon")
            .toDomainOrNull()!!
        assertEquals(NoticeSeverity.Info, notice.severity)
        assertNull(notice.imageUrl)
        assertNull(notice.endsAt)
    }

    @Test
    fun aNoticeWithoutIdOrTitleIsSkipped() {
        assertNull(dto.copy(id = null).toDomainOrNull())
        assertNull(dto.copy(title = " ").toDomainOrNull())
    }

    private val banner = BannerDto(
        id = "b1",
        placement = "home_top",
        title = "20% off",
        imageUrl = "https://cdn.example.com/b.png",
        linkType = "web",
        link = "https://example.com/offer",
    )

    @Test
    fun mapsBannerLinks() {
        assertEquals(BannerPlacement.HomeTop, banner.toDomainOrNull()!!.placement)
        assertEquals(BannerLink.Web("https://example.com/offer"), banner.toDomainOrNull()!!.link)
        assertEquals(BannerLink.Screen("plans/pro"), banner.copy(linkType = "screen", link = "plans/pro").toDomainOrNull()!!.link)
        assertNull(banner.copy(linkType = null, link = null).toDomainOrNull()!!.link)
    }

    @Test
    fun unsafeLinksAreDroppedButTheBannerStays() {
        assertNull(banner.copy(link = "http://example.com").toDomainOrNull()!!.link)
        assertNull(banner.copy(link = "https://user@example.com").toDomainOrNull()!!.link)
        assertNull(banner.copy(linkType = "screen", link = "../Settings").toDomainOrNull()!!.link)
        assertNull(banner.copy(linkType = "app", link = "settings").toDomainOrNull()!!.link)
    }

    @Test
    fun bannersWithUnknownPlacementOrNoHttpsImageAreSkipped() {
        assertNull(banner.copy(placement = "sidebar").toDomainOrNull())
        assertNull(banner.copy(imageUrl = "http://cdn.example.com/b.png").toDomainOrNull())
    }
}
