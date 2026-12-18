package bd.kmp.notification.domain.usecase

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notification.domain.model.InboxItem
import bd.kmp.notification.domain.repository.InboxRepository

class GetInboxUseCase(private val repository: InboxRepository) {
    suspend operator fun invoke(): ResultNet<List<InboxItem>, NetworkError> = repository.inbox()
}
