package bd.kmp.flowers.domain.repository

import bd.kmp.flowers.domain.model.FlowerModel
import bd.kmp.flowers.domain.model.FlowersModel
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet

interface FlowerListRepository {
    suspend fun getFlowers(): ResultNet<FlowersModel, NetworkError>

    /** From the cache when possible, otherwise loads the list. */
    suspend fun getFlowerById(id: Int): ResultNet<FlowerModel, NetworkError>
}
