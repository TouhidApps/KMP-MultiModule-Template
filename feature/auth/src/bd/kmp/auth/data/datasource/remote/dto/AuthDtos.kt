package bd.kmp.auth.data.datasource.remote.dto

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class SignInRequestDto(
    @SerialName("email") val email: String,
    @SerialName("password") val password: String,
)

@Serializable
data class RegisterRequestDto(
    @SerialName("email") val email: String,
    @SerialName("password") val password: String,
    @SerialName("name") val name: String?,
)

@Serializable
data class CodeRequestDto(@SerialName("email") val email: String)

@Serializable
data class VerifyCodeRequestDto(
    @SerialName("email") val email: String,
    @SerialName("code") val code: String,
)

@Serializable
data class IdTokenRequestDto(
    @SerialName("idToken") val idToken: String,
    @SerialName("nonce") val nonce: String?,
    @SerialName("name") val name: String?,
)

@Serializable
data class SessionDto(
    @SerialName("accessToken") val accessToken: String? = null,
    @SerialName("refreshToken") val refreshToken: String? = null,
    @SerialName("user") val user: UserDto? = null,
)

@Serializable
data class UserDto(
    @SerialName("id") val id: String? = null,
    @SerialName("email") val email: String? = null,
    @SerialName("name") val name: String? = null,
)

@Serializable
data class LegalDocumentDto(@SerialName("id") val id: String? = null)

@Serializable
data class AcceptancesRequestDto(
    @SerialName("versionIds") val versionIds: List<String>,
    @SerialName("source") val source: String,
    @SerialName("locale") val locale: String,
    @SerialName("platform") val platform: String,
    @SerialName("appBuild") val appBuild: Int,
)

/** The error part of an error answer, with the fields a 422 names. */
@Serializable
data class AuthErrorBodyDto(@SerialName("error") val error: AuthErrorDto? = null)

@Serializable
data class AuthErrorDto(
    @SerialName("code") val code: String? = null,
    @SerialName("fields") val fields: Map<String, List<String>> = emptyMap(),
)
