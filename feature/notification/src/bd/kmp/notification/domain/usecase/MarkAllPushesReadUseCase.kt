package bd.kmp.notification.domain.usecase

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notification.domain.repository.InboxRepository

class MarkAllPushesReadUseCase(private val repository: InboxRepository) {
    suspend operator fun invoke(): ResultNet<Int, NetworkError> = repository.markAllRead()
}
