package bd.kmp.help.data.dto

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** `url`, `locale`, `answerHtml` and `fallback` also come; the app renders `answerMd`. */
@Serializable
data class FaqsDto(@SerialName("items") val items: List<FaqDto> = emptyList())

@Serializable
data class FaqDto(
    @SerialName("id") val id: String? = null,
    @SerialName("question") val question: String? = null,
    @SerialName("answerMd") val answerMd: String? = null,
)

@Serializable
data class FeedbackSentDto(
    @SerialName("id") val id: String? = null,
    @SerialName("createdAt") val createdAt: String? = null,
)

/** The error part of an error answer, with the fields a 422 names. */
@Serializable
data class ErrorBodyDto(@SerialName("error") val error: ErrorDto? = null)

@Serializable
data class ErrorDto(
    @SerialName("code") val code: String? = null,
    @SerialName("fields") val fields: Map<String, List<String>> = emptyMap(),
)
