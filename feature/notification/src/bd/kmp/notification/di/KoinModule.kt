package bd.kmp.notification.di

import bd.kmp.common.push.PushEventReporter
import bd.kmp.notification.data.api.InboxApi
import bd.kmp.notification.data.api.InboxApiImpl
import bd.kmp.notification.data.api.PushEventsApi
import bd.kmp.notification.data.api.PushEventsApiImpl
import bd.kmp.notification.data.repository.InboxRepositoryImpl
import bd.kmp.notification.data.repository.PushEventSender
import bd.kmp.notification.domain.PushTapHandler
import bd.kmp.notification.domain.repository.InboxRepository
import bd.kmp.notification.domain.usecase.GetInboxUseCase
import bd.kmp.notification.domain.usecase.MarkAllPushesReadUseCase
import bd.kmp.notification.domain.usecase.MarkPushReadUseCase
import bd.kmp.notification.domain.usecase.RefreshUnreadUseCase
import bd.kmp.notification.presentation.NotificationViewModel
import bd.kmp.notification.presentation.badge.NotificationBadgeViewModel
import bd.kmp.ui.LocalizationManager
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

/** Needs from the app: HttpClient, InstallationId and PushTaps. */
val notificationModule: Module = module {
    factory<InboxApi> {
        InboxApiImpl(get(), get(), language = { LocalizationManager.currentLanguage.name.lowercase() })
    }
    // single: the list and the bell share the unread count.
    single<InboxRepository> { InboxRepositoryImpl(get()) }
    factory<PushEventsApi> { PushEventsApiImpl(get()) }
    // single: one queue for the app, which outlives every screen.
    single<PushEventReporter> {
        PushEventSender(get(), get(), scope = CoroutineScope(SupervisorJob() + Dispatchers.Default))
    }
    single { PushTapHandler(get(), get()) }

    factory { GetInboxUseCase(get()) }
    factory { MarkPushReadUseCase(get()) }
    factory { MarkAllPushesReadUseCase(get()) }
    factory { RefreshUnreadUseCase(get()) }

    viewModel { NotificationViewModel(get(), get(), get(), get()) }
    viewModel { NotificationBadgeViewModel(get(), get<InboxRepository>().unread) }
}
