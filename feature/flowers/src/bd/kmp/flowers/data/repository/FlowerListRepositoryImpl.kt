package bd.kmp.flowers.data.repository

import bd.kmp.flowers.data.datasource.remote.api.FlowerListApi
import bd.kmp.flowers.data.mapper.toDomain
import bd.kmp.flowers.domain.model.FlowerModel
import bd.kmp.flowers.domain.model.FlowersModel
import bd.kmp.flowers.domain.repository.FlowerListRepository
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.safeApiCall

/**
 * Keeps the last loaded list in memory so the details screen opens without a
 * second request. Registered as a Koin `single` so both screens share it.
 */
class FlowerListRepositoryImpl(
    private val api: FlowerListApi,
) : FlowerListRepository {

    private var cachedFlowers: List<FlowerModel> = emptyList()

    override suspend fun getFlowers(): ResultNet<FlowersModel, NetworkError> = safeApiCall {
        api.getFlowers().toDomain().also { cachedFlowers = it.flowers }
    }

    override suspend fun getFlowerById(id: Int): ResultNet<FlowerModel, NetworkError> {
        cachedFlowers.firstOrNull { it.id == id }?.let { return ResultNet.Success(it) }

        // Empty cache: the details screen was restored on its own (process death).
        return when (val result = getFlowers()) {
            is ResultNet.Error -> result
            is ResultNet.Success -> result.data.flowers.firstOrNull { it.id == id }
                ?.let { ResultNet.Success(it) }
                ?: ResultNet.Error(NetworkError.NotFound(log = "Flower $id not found"))
        }
    }
}
