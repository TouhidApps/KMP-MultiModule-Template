package bd.kmp.flowers.data.mapper

import bd.kmp.flowers.data.datasource.remote.dto.FlowerDto
import bd.kmp.flowers.data.datasource.remote.dto.FlowersDto
import bd.kmp.flowers.domain.model.FlowerModel
import bd.kmp.flowers.domain.model.FlowersModel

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
