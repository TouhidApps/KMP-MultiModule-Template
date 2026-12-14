package bd.kmp.flowers.domain.usecase

import bd.kmp.flowers.domain.model.FlowersModel
import bd.kmp.flowers.domain.repository.FlowerListRepository
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet

class GetFlowersUseCase(private val repository: FlowerListRepository) {
    suspend operator fun invoke(): ResultNet<FlowersModel, NetworkError> = repository.getFlowers()
}
