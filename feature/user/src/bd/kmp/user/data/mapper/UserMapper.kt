package bd.kmp.user.data.mapper

import bd.kmp.common.error.UiError
import bd.kmp.network.HttpStatusException
import bd.kmp.network.appJson
import bd.kmp.network.asNetworkError
import bd.kmp.network.toUiError
import bd.kmp.user.data.datasource.remote.dto.ProfileDto
import bd.kmp.user.data.datasource.remote.dto.UserErrorBodyDto
import bd.kmp.user.domain.model.Profile
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.model.UserField
import kotlinx.serialization.SerializationException

internal fun ProfileDto.toDomain() = Profile(
    id = id.orEmpty(),
    email = email.orEmpty(),
    name = name,
    hasPassword = hasPassword ?: true,
    photoUrl = photoUrl,
)

/** Reads `error.code` (and `error.fields` for a 422) from the answer. */
internal fun HttpStatusException.toUserError(): UserError {
    val error = try {
        appJson.decodeFromString<UserErrorBodyDto>(body).error
    } catch (e: SerializationException) {
        null
    } catch (e: IllegalArgumentException) {
        null
    }
    return when {
        code == PAYLOAD_TOO_LARGE -> UserError.InvalidField(UserField.Photo)
        error?.code == "too_many_requests" -> UserError.TooManyRequests
        error?.code == "validation_error" ->
            error.fields.keys.firstNotNullOfOrNull(::fieldOf)?.let(UserError::InvalidField)
                ?: UserError.Network(UiError.Unknown)
        else -> asNetworkError().toUiError().let { ui ->
            if (ui == UiError.Unauthorized) UserError.NotSignedIn else UserError.Network(ui)
        }
    }
}

private const val PAYLOAD_TOO_LARGE = 413

private fun fieldOf(name: String): UserField? = when (name) {
    "name" -> UserField.Name
    "photo" -> UserField.Photo
    "currentPassword" -> UserField.CurrentPassword
    "newPassword" -> UserField.NewPassword
    "email" -> UserField.Email
    "code" -> UserField.Code
    "password" -> UserField.Password
    else -> null
}
