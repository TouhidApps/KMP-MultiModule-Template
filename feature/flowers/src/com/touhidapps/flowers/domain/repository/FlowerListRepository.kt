package com.touhidapps.flowers.domain.repository

import com.touhidapps.flowers.domain.model.FlowerModel
import com.touhidapps.flowers.domain.model.FlowersModel
import com.touhidapps.network.NetworkError
import com.touhidapps.network.ResultNet

interface FlowerListRepository {
    suspend fun getFlowers(): ResultNet<FlowersModel, NetworkError>

    /** From the cache when possible, otherwise loads the list. */
    suspend fun getFlowerById(id: Int): ResultNet<FlowerModel, NetworkError>
}
