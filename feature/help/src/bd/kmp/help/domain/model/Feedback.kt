package bd.kmp.help.domain.model

import bd.kmp.common.error.UiError
import bd.kmp.network.ErrorNet

enum class FeedbackCategory(val apiValue: String) {
    Bug("bug"),
    Feature("feature"),
    Question("question"),
    Complaint("complaint"),
    Praise("praise"),
    Other("other"),
}

/** A picture the user attached, already a JPEG made small by the picker. */
class Screenshot(val fileName: String, val bytes: ByteArray) {
    companion object {
        /** The server's limit. */
        const val MAX_BYTES = 5 * 1024 * 1024
    }
}

/** A message ready to send: checked and trimmed. [email] null when there is none. */
data class Feedback(
    val category: FeedbackCategory,
    val message: String,
    val email: String?,
    val screenshot: Screenshot?,
)

/** A form field an error can point at (the API's `fields` keys). */
enum class FeedbackField { Category, Message, Email, Screenshot }

sealed interface FeedbackError : ErrorNet {
    data class InvalidField(val field: FeedbackField) : FeedbackError
    data object TooManyRequests : FeedbackError

    /** No connection, a server problem and the like. */
    data class Network(val error: UiError) : FeedbackError
}
