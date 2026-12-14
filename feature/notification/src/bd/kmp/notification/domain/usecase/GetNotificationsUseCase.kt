package bd.kmp.notification.domain.usecase

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notification.domain.model.NotificationListData
import bd.kmp.notification.domain.repository.NotificationRepository

class GetNotificationsUseCase(private val repository: NotificationRepository) {
    suspend operator fun invoke(): ResultNet<NotificationListData, NetworkError> = repository.getNotifications()
}
