package bd.kmp.help.di

import bd.kmp.common.env.AppEnvironment
import bd.kmp.common.platform.currentAppPlatform
import bd.kmp.common.platform.currentDeviceDetails
import bd.kmp.help.data.api.FaqApi
import bd.kmp.help.data.api.FaqApiImpl
import bd.kmp.help.data.api.FeedbackApi
import bd.kmp.help.data.api.FeedbackApiImpl
import bd.kmp.help.data.api.FeedbackDevice
import bd.kmp.help.data.repository.FaqRepositoryImpl
import bd.kmp.help.data.repository.FeedbackRepositoryImpl
import bd.kmp.help.domain.repository.FaqRepository
import bd.kmp.help.domain.repository.FeedbackRepository
import bd.kmp.help.domain.repository.SignedInCheck
import bd.kmp.help.domain.usecase.GetFaqsUseCase
import bd.kmp.help.domain.usecase.SendFeedbackUseCase
import bd.kmp.help.domain.usecase.ShouldAskEmailUseCase
import bd.kmp.help.presentation.faq.FaqViewModel
import bd.kmp.help.presentation.feedback.FeedbackViewModel
import bd.kmp.network.TokenStore
import bd.kmp.ui.LocalizationManager
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

/** Needs from the app: HttpClient, ResponseCache, InstallationId, AppEnvironment and TokenStore. */
val helpModule: Module = module {
    val language = { LocalizationManager.currentLanguage.name.lowercase() }

    factory<FaqApi> { FaqApiImpl(get(), language) }
    factory<FeedbackApi> {
        val env = get<AppEnvironment>()
        val details = currentDeviceDetails()
        val device = FeedbackDevice(
            platform = currentAppPlatform.apiValue,
            appVersion = env.versionName,
            build = env.versionCode,
            osVersion = details.osVersion,
            model = details.model,
        )
        FeedbackApiImpl(get(), get(), device, language)
    }
    factory<FaqRepository> { FaqRepositoryImpl(get(), get()) }
    factory<FeedbackRepository> { FeedbackRepositoryImpl(get()) }
    factory { SignedInCheck { get<TokenStore>().load() != null } }

    factory { GetFaqsUseCase(get()) }
    factory { SendFeedbackUseCase(get()) }
    factory { ShouldAskEmailUseCase(get()) }

    viewModel { FaqViewModel(get()) }
    viewModel { FeedbackViewModel(get(), get()) }
}
