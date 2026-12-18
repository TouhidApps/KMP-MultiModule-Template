package bd.kmp.notice.data.repository

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.requireData
import bd.kmp.network.safeApiCall
import bd.kmp.notice.data.api.BannerApi
import bd.kmp.notice.data.mapper.toDomainOrNull
import bd.kmp.notice.domain.model.Banner
import bd.kmp.notice.domain.model.BannerPlacement
import bd.kmp.notice.domain.repository.BannerRepository

class BannerRepositoryImpl(private val api: BannerApi) : BannerRepository {

    override suspend fun banners(placement: BannerPlacement): ResultNet<List<Banner>, NetworkError> = safeApiCall {
        api.banners(placement.apiValue).requireData().items
            .mapNotNull { it.toDomainOrNull() }
            .filter { it.placement == placement }
    }

    /** A 404 means the banner ended meanwhile; the click doesn't matter then. */
    override suspend fun click(id: String) {
        safeApiCall { api.click(id) }
    }
}
