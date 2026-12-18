package bd.kmp.notice.domain.repository

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notice.domain.model.Banner
import bd.kmp.notice.domain.model.BannerPlacement

interface BannerRepository {
    /** The banners saved for [placement] within the last day; null when none. */
    fun saved(placement: BannerPlacement): List<Banner>?

    /** The live banners for [placement], highest priority first. */
    suspend fun banners(placement: BannerPlacement): ResultNet<List<Banner>, NetworkError>

    /** Counts a tap; failures are ignored. */
    suspend fun click(id: String)
}
