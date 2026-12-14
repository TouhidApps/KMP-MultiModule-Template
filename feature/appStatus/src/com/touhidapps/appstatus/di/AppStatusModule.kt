package com.touhidapps.appstatus.di

import com.touhidapps.appstatus.data.local.AppStatusLocalStoreImpl
import com.touhidapps.appstatus.data.repository.AppStatusRepositoryImpl
import com.touhidapps.appstatus.data.source.AppStatusApi
import com.touhidapps.appstatus.data.source.AppStatusSource
import com.touhidapps.appstatus.domain.repository.AppStatusLocalStore
import com.touhidapps.appstatus.domain.repository.AppStatusRepository
import com.touhidapps.appstatus.domain.usecase.CheckAppStatusUseCase
import com.touhidapps.appstatus.domain.usecase.ResolveAlert
import com.touhidapps.appstatus.presentation.AppStatusViewModel
import com.touhidapps.common.platform.currentAppPlatform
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
