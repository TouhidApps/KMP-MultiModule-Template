package bd.kmp.auth.data.mapper

import bd.kmp.auth.data.datasource.remote.dto.AuthErrorBodyDto
import bd.kmp.auth.data.datasource.remote.dto.UserDto
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.auth.domain.model.AuthUser
import bd.kmp.network.HttpStatusException
import bd.kmp.network.appJson
import bd.kmp.network.asNetworkError
import bd.kmp.network.toUiError
import kotlinx.serialization.SerializationException

internal fun UserDto.toDomain() = AuthUser(id = id.orEmpty(), email = email.orEmpty(), name = name)

/** Reads `error.code` (and `error.fields` for a 422) from the answer. */
internal fun HttpStatusException.toAuthError(): AuthError {
    val error = try {
        appJson.decodeFromString<AuthErrorBodyDto>(body).error
    } catch (e: SerializationException) {
        null
    } catch (e: IllegalArgumentException) {
        null
    }
    return when (error?.code) {
        "invalid_credentials" -> AuthError.InvalidCredentials
        "invalid_code" -> AuthError.InvalidCode
        "invalid_id_token" -> AuthError.InvalidIdToken
        "provider_disabled" -> AuthError.ProviderDisabled
        "account_suspended" -> AuthError.AccountSuspended
        "sign_up_closed" -> AuthError.SignUpClosed
        "too_many_requests" -> AuthError.TooManyRequests
        "validation_error" -> error.fields.keys.firstNotNullOfOrNull(::fieldOf)?.let(AuthError::InvalidField)
            // A Google or Apple token without a verified email (`idToken`).
            ?: AuthError.InvalidIdToken
        else -> AuthError.Network(asNetworkError().toUiError())
    }
}

private fun fieldOf(name: String): AuthField? = when (name) {
    "email" -> AuthField.Email
    "password" -> AuthField.Password
    "name" -> AuthField.Name
    "code" -> AuthField.Code
    else -> null
}
