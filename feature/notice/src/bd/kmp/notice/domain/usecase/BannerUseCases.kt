package bd.kmp.notice.domain.usecase

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.cache.savedThenFresh
import bd.kmp.notice.domain.model.Banner
import bd.kmp.notice.domain.model.BannerPlacement
import bd.kmp.notice.domain.repository.BannerRepository
import kotlinx.coroutines.flow.Flow

/** The saved banners first (if any), then the server's. */
class GetBannersUseCase(private val repository: BannerRepository) {
    operator fun invoke(placement: BannerPlacement): Flow<ResultNet<List<Banner>, NetworkError>> =
        savedThenFresh({ repository.saved(placement) }) { repository.banners(placement) }
}

class ReportBannerClickUseCase(private val repository: BannerRepository) {
    suspend operator fun invoke(banner: Banner) = repository.click(banner.id)
}
