package bd.kmp.flowers.data.datasource.remote.api

import bd.kmp.flowers.data.datasource.remote.dto.FlowersDto

/** Remote flower endpoints. Returns DTOs and may throw; the repository wraps it. */
interface FlowerListApi {
    suspend fun getFlowers(): FlowersDto
}
