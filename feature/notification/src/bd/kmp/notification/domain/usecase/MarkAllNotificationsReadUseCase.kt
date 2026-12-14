package bd.kmp.notification.domain.usecase

import bd.kmp.notification.domain.repository.NotificationRepository

class MarkAllNotificationsReadUseCase(private val repository: NotificationRepository) {
    operator fun invoke() = repository.markAllRead()
}
