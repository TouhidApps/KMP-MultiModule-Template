package com.touhidapps.flowers.fakes

import com.touhidapps.flowers.data.datasource.remote.api.FlowerListApi
import com.touhidapps.flowers.data.datasource.remote.dto.FlowerDto
import com.touhidapps.flowers.data.datasource.remote.dto.FlowersDto
import com.touhidapps.flowers.data.datasource.remote.dto.ImgDataDto

class FakeFlowerListApi(
    var response: () -> FlowersDto = { FlowersDto(listOf(flowerDto(1, "Rose"), flowerDto(2, "Lily"))) },
) : FlowerListApi {
    var calls = 0
        private set

    override suspend fun getFlowers(): FlowersDto {
        calls++
        return response()
    }
}

fun flowerDto(id: Int?, name: String?) = FlowerDto(
    id = id,
    isActive = true,
    name = name,
    details = "Details of $name",
    imgData = ImgDataDto(fileName = "$name.jpg", baseUrl = "https://test.local/img/"),
    attributes = listOf("red"),
)
