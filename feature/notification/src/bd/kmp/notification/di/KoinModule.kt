package bd.kmp.notification.di

import bd.kmp.notification.data.datasource.remote.api.NotificationApi
import bd.kmp.notification.data.datasource.remote.api.NotificationApiImpl
import bd.kmp.notification.data.repository.NotificationRepositoryImpl
import bd.kmp.notification.domain.repository.NotificationRepository
import bd.kmp.notification.domain.usecase.GetNotificationsUseCase
import bd.kmp.notification.domain.usecase.MarkAllNotificationsReadUseCase
import bd.kmp.notification.domain.usecase.MarkNotificationReadUseCase
import bd.kmp.notification.presentation.NotificationViewModel
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val notificationModule: Module = module {
    factory<NotificationApi> { NotificationApiImpl(get()) }
    // single: the list is shown from more than one place (More menu badge,
    // the list screen itself), and read-state should be shared between them.
    single<NotificationRepository> { NotificationRepositoryImpl(get()) }

    factory { GetNotificationsUseCase(get()) }
    factory { MarkNotificationReadUseCase(get()) }
    factory { MarkAllNotificationsReadUseCase(get()) }

    viewModel { NotificationViewModel(get(), get(), get()) }
}
