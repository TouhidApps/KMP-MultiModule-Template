package bd.kmp.help.domain.repository

import bd.kmp.help.domain.model.Faq
import bd.kmp.help.domain.model.Feedback
import bd.kmp.help.domain.model.FeedbackError
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet

interface FaqRepository {
    /** The questions saved last time, for this language; null when none. */
    fun saved(): List<Faq>?

    /** The shown questions, in the admin's order, from the server (then saved). */
    suspend fun faqs(): ResultNet<List<Faq>, NetworkError>
}

interface FeedbackRepository {
    suspend fun send(feedback: Feedback): ResultNet<Unit, FeedbackError>
}

/** Whether someone is signed in: their account's email is used, so the form doesn't ask for one. */
fun interface SignedInCheck {
    suspend fun isSignedIn(): Boolean
}
