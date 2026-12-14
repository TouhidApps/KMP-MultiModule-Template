package com.touhidapps.flowers.data.datasource.remote.source

import com.touhidapps.flowers.data.datasource.remote.api.FlowerListApi
import com.touhidapps.flowers.data.datasource.remote.dto.FlowersDto
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.get
import io.ktor.client.request.parameter

class FlowerListSource(
    private val client: HttpClient,
) : FlowerListApi {

    override suspend fun getFlowers(): FlowersDto =
        client.get(ApiUrls.FLOWERS) {
            parameter("option", 2)
        }.body()
}
