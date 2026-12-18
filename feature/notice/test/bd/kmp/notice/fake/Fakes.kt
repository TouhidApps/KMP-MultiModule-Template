package bd.kmp.notice.fake

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notice.domain.model.Banner
import bd.kmp.notice.domain.model.BannerLink
import bd.kmp.notice.domain.model.BannerPlacement
import bd.kmp.notice.domain.model.Notice
import bd.kmp.notice.domain.model.NoticeSeverity
import bd.kmp.notice.domain.repository.BannerRepository
import bd.kmp.notice.domain.repository.DismissedNotices
import bd.kmp.notice.domain.repository.NoticeRepository

fun notice(id: String, severity: NoticeSeverity = NoticeSeverity.Info, dismissible: Boolean = true) = Notice(
    id = id,
    severity = severity,
    dismissible = dismissible,
    title = "Title $id",
    bodyMd = "Body of $id",
    imageUrl = null,
    startsAt = null,
    endsAt = null,
)

fun banner(id: String, link: BannerLink? = BannerLink.Screen("settings")) = Banner(
    id = id,
    placement = BannerPlacement.HomeTop,
    title = "Banner $id",
    imageUrl = "https://cdn.example.com/$id.png",
    link = link,
)

class FakeNoticeRepository(
    var result: ResultNet<List<Notice>, NetworkError> = ResultNet.Success(emptyList()),
    var saved: List<Notice>? = null,
) : NoticeRepository {
    var calls = 0
        private set
    private var last: List<Notice> = emptyList()

    override suspend fun notices(): ResultNet<List<Notice>, NetworkError> {
        calls++
        return result.also { if (it is ResultNet.Success) last = it.data }
    }

    override fun saved(): List<Notice>? = saved

    override fun cached(id: String): Notice? = (last.ifEmpty { saved.orEmpty() }).firstOrNull { it.id == id }
}

class FakeBannerRepository(
    var result: ResultNet<List<Banner>, NetworkError> = ResultNet.Success(emptyList()),
    var saved: List<Banner>? = null,
) : BannerRepository {
    val placements = mutableListOf<BannerPlacement>()
    val clicks = mutableListOf<String>()

    override suspend fun banners(placement: BannerPlacement): ResultNet<List<Banner>, NetworkError> {
        placements += placement
        return result
    }

    override fun saved(placement: BannerPlacement): List<Banner>? = saved

    override suspend fun click(id: String) {
        clicks += id
    }
}

class FakeDismissedNotices(initial: Set<String> = emptySet()) : DismissedNotices {
    private val ids = initial.toMutableSet()
    override fun ids(): Set<String> = ids
    override fun dismiss(id: String) {
        ids += id
    }
}
