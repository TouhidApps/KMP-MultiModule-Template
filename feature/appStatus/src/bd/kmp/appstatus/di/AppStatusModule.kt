package bd.kmp.appstatus.di

import bd.kmp.appstatus.data.local.AppStatusLocalStoreImpl
import bd.kmp.appstatus.data.repository.AppStatusRepositoryImpl
import bd.kmp.appstatus.domain.repository.AppStatusLocalStore
import bd.kmp.appstatus.domain.repository.AppStatusRepository
import bd.kmp.appstatus.domain.usecase.CheckAppStatusUseCase
import bd.kmp.appstatus.domain.usecase.ResolveAlert
import bd.kmp.appstatus.presentation.AppStatusViewModel
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module
import kotlin.time.Clock

/** Needs from the app: AppConfigRepository, MaintenanceSignal and KeyValueStore. */
val appStatusModule: Module = module {
    factory<AppStatusLocalStore> { AppStatusLocalStoreImpl(get()) }
    factory<AppStatusRepository> { AppStatusRepositoryImpl(config = get(), store = get(), clock = Clock.System) }
    factory { CheckAppStatusUseCase(get()) }
    factory { ResolveAlert() }
    viewModel { AppStatusViewModel(get(), get(), get(), get(), Clock.System) }
}
