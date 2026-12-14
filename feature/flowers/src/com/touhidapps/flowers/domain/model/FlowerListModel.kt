package com.touhidapps.flowers.domain.model

data class FlowersModel(
    val flowers: List<FlowerModel> = emptyList(),
)

data class FlowerModel(
    val id: Int,
    val isActive: Boolean,
    val name: String,
    val details: String,
    val imageUrl: String,
    val attributes: List<String>,
)
