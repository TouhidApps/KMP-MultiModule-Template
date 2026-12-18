package bd.kmp.help.fake

import bd.kmp.help.domain.model.Faq
import bd.kmp.help.domain.model.Feedback
import bd.kmp.help.domain.model.FeedbackError
import bd.kmp.help.domain.repository.FaqRepository
import bd.kmp.help.domain.repository.FeedbackRepository
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet

fun faq(id: String) = Faq(id, "Question $id?", "Answer **$id**.")

class FakeFaqRepository(
    var result: ResultNet<List<Faq>, NetworkError> = ResultNet.Success(emptyList()),
    var saved: List<Faq>? = null,
) : FaqRepository {
    override fun saved() = saved
    override suspend fun faqs() = result
}

class FakeFeedbackRepository(
    var result: ResultNet<Unit, FeedbackError> = ResultNet.Success(Unit),
) : FeedbackRepository {
    val sent = mutableListOf<Feedback>()
    override suspend fun send(feedback: Feedback): ResultNet<Unit, FeedbackError> {
        sent += feedback
        return result
    }
}
