package com.touhidapps.flowers.domain.usecase

import com.touhidapps.flowers.domain.model.FlowersModel
import com.touhidapps.flowers.domain.repository.FlowerListRepository
import com.touhidapps.network.NetworkError
import com.touhidapps.network.ResultNet

class GetFlowersUseCase(private val repository: FlowerListRepository) {
    suspend operator fun invoke(): ResultNet<FlowersModel, NetworkError> = repository.getFlowers()
}
