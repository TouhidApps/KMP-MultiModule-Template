package bd.kmp.appstatus.domain.usecase

import bd.kmp.appstatus.domain.model.AppStatus
import bd.kmp.appstatus.domain.repository.AppStatusRepository
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet

class CheckAppStatusUseCase(private val repository: AppStatusRepository) {
    suspend operator fun invoke(): ResultNet<AppStatus, NetworkError> = repository.check()
}
