package bd.kmp.notification.domain.usecase

import bd.kmp.notification.domain.repository.NotificationRepository

class MarkNotificationReadUseCase(private val repository: NotificationRepository) {
    operator fun invoke(id: Int) = repository.markRead(id)
}
