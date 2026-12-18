package bd.kmp.notification.domain.usecase

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notification.domain.repository.InboxRepository

class MarkPushReadUseCase(private val repository: InboxRepository) {
    suspend operator fun invoke(id: String): ResultNet<Int, NetworkError> = repository.markRead(listOf(id))
}
