package bd.kmp.flowers.domain.usecase

import bd.kmp.flowers.domain.model.FlowerModel
import bd.kmp.flowers.domain.repository.FlowerListRepository
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet

class GetFlowerByIdUseCase(private val repository: FlowerListRepository) {
    suspend operator fun invoke(id: Int): ResultNet<FlowerModel, NetworkError> = repository.getFlowerById(id)
}
