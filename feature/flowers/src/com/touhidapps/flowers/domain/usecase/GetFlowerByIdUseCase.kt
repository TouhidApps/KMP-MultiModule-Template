package com.touhidapps.flowers.domain.usecase

import com.touhidapps.flowers.domain.model.FlowerModel
import com.touhidapps.flowers.domain.repository.FlowerListRepository
import com.touhidapps.network.NetworkError
import com.touhidapps.network.ResultNet

class GetFlowerByIdUseCase(private val repository: FlowerListRepository) {
    suspend operator fun invoke(id: Int): ResultNet<FlowerModel, NetworkError> = repository.getFlowerById(id)
}
