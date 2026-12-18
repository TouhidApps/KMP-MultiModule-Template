package bd.kmp.notice.di

import bd.kmp.common.platform.currentAppPlatform
import bd.kmp.notice.data.api.BannerApi
import bd.kmp.notice.data.api.BannerApiImpl
import bd.kmp.notice.data.api.NoticeApi
import bd.kmp.notice.data.api.NoticeApiImpl
import bd.kmp.notice.data.repository.BannerRepositoryImpl
import bd.kmp.notice.data.repository.DismissedNoticesStore
import bd.kmp.notice.data.repository.NoticeRepositoryImpl
import bd.kmp.notice.domain.model.BannerPlacement
import bd.kmp.notice.domain.repository.BannerRepository
import bd.kmp.notice.domain.repository.DismissedNotices
import bd.kmp.notice.domain.repository.NoticeRepository
import bd.kmp.notice.domain.usecase.DismissNoticeUseCase
import bd.kmp.notice.domain.usecase.GetBannersUseCase
import bd.kmp.notice.domain.usecase.GetHomeNoticeUseCase
import bd.kmp.notice.domain.usecase.GetNoticeUseCase
import bd.kmp.notice.domain.usecase.GetNoticesUseCase
import bd.kmp.notice.domain.usecase.ReportBannerClickUseCase
import bd.kmp.notice.presentation.banner.BannerSlotViewModel
import bd.kmp.notice.presentation.card.NoticeCardViewModel
import bd.kmp.notice.presentation.details.NoticeDetailsViewModel
import bd.kmp.notice.presentation.list.NoticeListViewModel
import bd.kmp.ui.LocalizationManager
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

/** Needs from the app: HttpClient, ResponseCache and KeyValueStore. */
val noticeModule: Module = module {
    val language = { LocalizationManager.currentLanguage.name.lowercase() }
    val platform = currentAppPlatform.apiValue

    factory<NoticeApi> { NoticeApiImpl(get(), platform, language) }
    factory<BannerApi> { BannerApiImpl(get(), platform, language) }
    // single: the list, the home card and a notice's page share the last answer.
    single<NoticeRepository> { NoticeRepositoryImpl(get(), get()) }
    single<BannerRepository> { BannerRepositoryImpl(get(), get()) }
    single<DismissedNotices> { DismissedNoticesStore(get()) }

    factory { GetNoticesUseCase(get()) }
    factory { GetNoticeUseCase(get()) }
    factory { GetHomeNoticeUseCase(get(), get()) }
    factory { DismissNoticeUseCase(get()) }
    factory { GetBannersUseCase(get()) }
    factory { ReportBannerClickUseCase(get()) }

    viewModel { NoticeListViewModel(get()) }
    viewModel { (noticeId: String) -> NoticeDetailsViewModel(noticeId, get()) }
    viewModel { NoticeCardViewModel(get(), get()) }
    viewModel { (placement: BannerPlacement) -> BannerSlotViewModel(placement, get(), get()) }
}
