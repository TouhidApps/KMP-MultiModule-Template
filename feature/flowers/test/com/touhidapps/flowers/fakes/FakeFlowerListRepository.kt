package com.touhidapps.flowers.fakes

import com.touhidapps.flowers.domain.model.FlowerModel
import com.touhidapps.flowers.domain.model.FlowersModel
import com.touhidapps.flowers.domain.repository.FlowerListRepository
import com.touhidapps.network.NetworkError
import com.touhidapps.network.ResultNet

class FakeFlowerListRepository(
    var flowers: ResultNet<FlowersModel, NetworkError> = ResultNet.Success(FlowersModel(listOf(flower(1, "Rose")))),
) : FlowerListRepository {

    override suspend fun getFlowers(): ResultNet<FlowersModel, NetworkError> = flowers

    override suspend fun getFlowerById(id: Int): ResultNet<FlowerModel, NetworkError> =
        when (val result = flowers) {
            is ResultNet.Error -> result
            is ResultNet.Success -> result.data.flowers.firstOrNull { it.id == id }
                ?.let { ResultNet.Success(it) }
                ?: ResultNet.Error(NetworkError.NotFound())
        }
}

fun flower(id: Int, name: String) = FlowerModel(
    id = id,
    isActive = true,
    name = name,
    details = "Details of $name",
    imageUrl = "https://test.local/img/$name.jpg",
    attributes = listOf("red"),
)
