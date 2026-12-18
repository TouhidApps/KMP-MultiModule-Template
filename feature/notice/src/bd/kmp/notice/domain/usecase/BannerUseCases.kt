package bd.kmp.notice.domain.usecase

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notice.domain.model.Banner
import bd.kmp.notice.domain.model.BannerPlacement
import bd.kmp.notice.domain.repository.BannerRepository

class GetBannersUseCase(private val repository: BannerRepository) {
    suspend operator fun invoke(placement: BannerPlacement): ResultNet<List<Banner>, NetworkError> =
        repository.banners(placement)
}

class ReportBannerClickUseCase(private val repository: BannerRepository) {
    suspend operator fun invoke(banner: Banner) = repository.click(banner.id)
}
