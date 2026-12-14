package com.touhidapps.flowers.data.datasource.remote.dto

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class FlowersDto(
    @SerialName("myJsonObject") val myJsonObject: List<FlowerDto> = emptyList(),
)

@Serializable
data class FlowerDto(
    @SerialName("id") val id: Int? = null,
    @SerialName("isActive") val isActive: Boolean? = null,
    @SerialName("name") val name: String? = null,
    @SerialName("details") val details: String? = null,
    @SerialName("imgData") val imgData: ImgDataDto? = null,
    @SerialName("attributes") val attributes: List<String>? = null,
)

@Serializable
data class ImgDataDto(
    @SerialName("fileName") val fileName: String? = null,
    @SerialName("baseUrl") val baseUrl: String? = null,
)
