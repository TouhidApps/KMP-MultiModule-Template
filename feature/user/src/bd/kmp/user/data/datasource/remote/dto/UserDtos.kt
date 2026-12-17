package bd.kmp.user.data.datasource.remote.dto

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class ProfileDto(
    @SerialName("id") val id: String? = null,
    @SerialName("email") val email: String? = null,
    @SerialName("name") val name: String? = null,
    @SerialName("hasPassword") val hasPassword: Boolean? = null,
    @SerialName("photoUrl") val photoUrl: String? = null,
)

/** A null name is left out, which clears it. */
@Serializable
data class NameRequestDto(@SerialName("name") val name: String?)

@Serializable
data class PasswordRequestDto(
    @SerialName("currentPassword") val currentPassword: String?,
    @SerialName("newPassword") val newPassword: String,
)

@Serializable
data class EmailCodeRequestDto(@SerialName("email") val email: String)

@Serializable
data class ChangeEmailRequestDto(
    @SerialName("email") val email: String,
    @SerialName("code") val code: String,
)

@Serializable
data class DeleteRequestDto(
    @SerialName("password") val password: String?,
    @SerialName("code") val code: String?,
)

@Serializable
data class UserErrorBodyDto(@SerialName("error") val error: UserErrorDto? = null)

@Serializable
data class UserErrorDto(
    @SerialName("code") val code: String? = null,
    @SerialName("fields") val fields: Map<String, List<String>> = emptyMap(),
)
