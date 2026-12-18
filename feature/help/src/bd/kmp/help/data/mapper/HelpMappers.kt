package bd.kmp.help.data.mapper

import bd.kmp.common.error.UiError
import bd.kmp.help.data.dto.ErrorBodyDto
import bd.kmp.help.data.dto.FaqDto
import bd.kmp.help.domain.model.Faq
import bd.kmp.help.domain.model.FeedbackError
import bd.kmp.help.domain.model.FeedbackField
import bd.kmp.network.HttpStatusException
import bd.kmp.network.appJson
import bd.kmp.network.asNetworkError
import bd.kmp.network.toUiError
import kotlinx.serialization.SerializationException

private const val PAYLOAD_TOO_LARGE = 413

/** Null when the question or answer is missing. */
internal fun FaqDto.toDomainOrNull(): Faq? {
    val id = id?.takeIf { it.isNotBlank() } ?: return null
    val question = question?.takeIf { it.isNotBlank() } ?: return null
    val answer = answerMd?.takeIf { it.isNotBlank() } ?: return null
    return Faq(id, question.trim(), answer)
}

/** Reads `error.code` (and `error.fields` for a 422) from the answer. */
internal fun HttpStatusException.toFeedbackError(): FeedbackError {
    val error = try {
        appJson.decodeFromString<ErrorBodyDto>(body).error
    } catch (e: SerializationException) {
        null
    } catch (e: IllegalArgumentException) {
        null
    }
    return when {
        code == PAYLOAD_TOO_LARGE -> FeedbackError.InvalidField(FeedbackField.Screenshot)
        error?.code == "too_many_requests" -> FeedbackError.TooManyRequests
        error?.code == "validation_error" ->
            error.fields.keys.firstNotNullOfOrNull(::fieldOf)?.let(FeedbackError::InvalidField)
                ?: FeedbackError.Network(UiError.Unknown)
        else -> FeedbackError.Network(asNetworkError().toUiError())
    }
}

private fun fieldOf(name: String): FeedbackField? = when (name) {
    "category" -> FeedbackField.Category
    "message" -> FeedbackField.Message
    "email" -> FeedbackField.Email
    "screenshot" -> FeedbackField.Screenshot
    else -> null
}
