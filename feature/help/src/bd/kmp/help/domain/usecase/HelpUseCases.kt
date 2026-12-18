package bd.kmp.help.domain.usecase

import bd.kmp.help.domain.model.Faq
import bd.kmp.help.domain.model.Feedback
import bd.kmp.help.domain.model.FeedbackCategory
import bd.kmp.help.domain.model.FeedbackError
import bd.kmp.help.domain.model.FeedbackField
import bd.kmp.help.domain.model.Screenshot
import bd.kmp.help.domain.repository.FaqRepository
import bd.kmp.help.domain.repository.FeedbackRepository
import bd.kmp.help.domain.repository.SignedInCheck
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.cache.savedThenFresh
import kotlinx.coroutines.flow.Flow

/** The saved questions first (if any), then the server's. */
class GetFaqsUseCase(private val repository: FaqRepository) {
    operator fun invoke(): Flow<ResultNet<List<Faq>, NetworkError>> =
        savedThenFresh(repository::saved, repository::faqs)
}

class ShouldAskEmailUseCase(private val signedIn: SignedInCheck) {
    suspend operator fun invoke(): Boolean = !signedIn.isSignedIn()
}

/** Checks the form as the server does, so a mistake shows without a call, then sends it. */
class SendFeedbackUseCase(private val repository: FeedbackRepository) {

    /** The form as typed. A blank [email] means none. */
    data class Draft(
        val category: FeedbackCategory?,
        val message: String,
        val email: String,
        val screenshot: Screenshot?,
    )

    suspend operator fun invoke(draft: Draft): ResultNet<Unit, FeedbackError> {
        val message = draft.message.trim()
        val email = draft.email.trim().ifEmpty { null }
        val invalid = when {
            draft.category == null -> FeedbackField.Category
            message.length !in MESSAGE_LENGTH -> FeedbackField.Message
            email != null && (email.length > MAX_EMAIL_LENGTH || !EMAIL.matches(email)) -> FeedbackField.Email
            (draft.screenshot?.bytes?.size ?: 0) > Screenshot.MAX_BYTES -> FeedbackField.Screenshot
            else -> null
        }
        if (invalid != null || draft.category == null) {
            return ResultNet.Error(FeedbackError.InvalidField(invalid ?: FeedbackField.Category))
        }
        return repository.send(Feedback(draft.category, message, email, draft.screenshot))
    }

    private companion object {
        val MESSAGE_LENGTH = 5..5000
        const val MAX_EMAIL_LENGTH = 254
        val EMAIL = Regex("^[^@\\s]+@[^@\\s]+\\.[^@\\s]+$")
    }
}
