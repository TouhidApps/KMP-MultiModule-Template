package com.touhidapps.flowers.data.mapper

import com.touhidapps.flowers.data.datasource.remote.dto.FlowerDto
import com.touhidapps.flowers.data.datasource.remote.dto.FlowersDto
import com.touhidapps.flowers.domain.model.FlowerModel
import com.touhidapps.flowers.domain.model.FlowersModel

fun FlowersDto.toDomain(): FlowersModel =
    FlowersModel(flowers = myJsonObject.mapNotNull { it.toDomainOrNull() })

/** An item without an id can't be opened, so it is dropped. */
private fun FlowerDto.toDomainOrNull(): FlowerModel? {
    val id = id ?: return null
    return FlowerModel(
        id = id,
        isActive = isActive ?: false,
        name = name.orEmpty(),
        details = details.orEmpty(),
        imageUrl = listOfNotNull(imgData?.baseUrl, imgData?.fileName).joinToString(""),
        attributes = attributes.orEmpty(),
    )
}
