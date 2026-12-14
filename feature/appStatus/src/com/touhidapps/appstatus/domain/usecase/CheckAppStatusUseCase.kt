package com.touhidapps.appstatus.domain.usecase

import com.touhidapps.appstatus.domain.model.AppStatus
import com.touhidapps.appstatus.domain.repository.AppStatusRepository
import com.touhidapps.network.NetworkError
import com.touhidapps.network.ResultNet

class CheckAppStatusUseCase(private val repository: AppStatusRepository) {
    suspend operator fun invoke(): ResultNet<AppStatus, NetworkError> = repository.check()
}
