package com.touhidapps.appstatus.data.dto

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class AppStatusDto(
    @SerialName("update") val update: UpdateDto? = null,
    @SerialName("maintenance") val maintenance: MaintenanceDto? = null,
    @SerialName("serverTime") val serverTime: String? = null,
)

@Serializable
data class UpdateDto(
    @SerialName("type") val type: String? = null,
    @SerialName("latestVersion") val latestVersion: String? = null,
    @SerialName("latestBuild") val latestBuild: Int? = null,
    @SerialName("storeUrl") val storeUrl: String? = null,
    @SerialName("remindAfterHours") val remindAfterHours: Int? = null,
    @SerialName("title") val title: String? = null,
    @SerialName("message") val message: String? = null,
)

@Serializable
data class MaintenanceDto(
    @SerialName("id") val id: String? = null,
    @SerialName("phase") val phase: String? = null,
    @SerialName("startsAt") val startsAt: String? = null,
    @SerialName("endsAt") val endsAt: String? = null,
    @SerialName("title") val title: String? = null,
    @SerialName("message") val message: String? = null,
)
