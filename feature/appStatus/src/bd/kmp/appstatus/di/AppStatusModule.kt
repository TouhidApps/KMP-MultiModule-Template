package bd.kmp.appstatus.di

import bd.kmp.appstatus.data.local.AppStatusLocalStoreImpl
import bd.kmp.appstatus.data.repository.AppStatusRepositoryImpl
import bd.kmp.appstatus.data.source.AppStatusApi
import bd.kmp.appstatus.data.source.AppStatusSource
import bd.kmp.appstatus.domain.repository.AppStatusLocalStore
import bd.kmp.appstatus.domain.repository.AppStatusRepository
import bd.kmp.appstatus.domain.usecase.CheckAppStatusUseCase
import bd.kmp.appstatus.domain.usecase.ResolveAlert
import bd.kmp.appstatus.presentation.AppStatusViewModel
import bd.kmp.common.platform.currentAppPlatform
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.core.qualifier.named
import org.koin.dsl.module
import kotlin.time.Clock

/** Qualifier for the `() -> String` that returns the current language code. */
val LocaleProvider = named("localeProvider")

/**
 * Needs from the app: AppEnvironment, HttpClient, MaintenanceSignal,
 * KeyValueStore and a `() -> String` named [LocaleProvider].
 */
val appStatusModule: Module = module {
    factory<AppStatusApi> { AppStatusSource(get()) }
    factory<AppStatusLocalStore> { AppStatusLocalStoreImpl(get()) }
    factory<AppStatusRepository> {
        AppStatusRepositoryImpl(
            api = get(),
            store = get(),
            env = get(),
            platform = currentAppPlatform,
            locale = get(LocaleProvider),
            clock = Clock.System,
        )
    }
    factory { CheckAppStatusUseCase(get()) }
    factory { ResolveAlert() }
    viewModel { AppStatusViewModel(get(), get(), get(), get(), Clock.System) }
}
