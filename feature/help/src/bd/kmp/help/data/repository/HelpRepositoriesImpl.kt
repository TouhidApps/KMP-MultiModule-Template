package bd.kmp.help.data.repository

import bd.kmp.help.data.api.FaqApi
import bd.kmp.help.data.api.FeedbackApi
import bd.kmp.help.data.dto.FaqsDto
import bd.kmp.help.data.mapper.toDomainOrNull
import bd.kmp.help.data.mapper.toFeedbackError
import bd.kmp.help.domain.model.Faq
import bd.kmp.help.domain.model.Feedback
import bd.kmp.help.domain.model.FeedbackError
import bd.kmp.help.domain.repository.FaqRepository
import bd.kmp.help.domain.repository.FeedbackRepository
import bd.kmp.network.ApiEnvelope
import bd.kmp.network.HttpStatusException
import bd.kmp.network.appJson
import bd.kmp.network.cache.CachedRead
import bd.kmp.network.cache.ResponseCache
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.asNetworkError
import bd.kmp.network.requireData
import bd.kmp.network.toUiError
import kotlinx.coroutines.CancellationException

/** Saved per language, so the questions show at once and offline. */
class FaqRepositoryImpl(private val api: FaqApi, cache: ResponseCache) : FaqRepository {

    private val read = CachedRead(
        cache = cache,
        key = api::cacheKey,
        decode = { body ->
            appJson.decodeFromString<ApiEnvelope<FaqsDto>>(body).requireData().items.mapNotNull { it.toDomainOrNull() }
        },
    )

    override fun saved(): List<Faq>? = read.saved()?.data

    override suspend fun faqs(): ResultNet<List<Faq>, NetworkError> = read.refresh(api::faqs)
}

class FeedbackRepositoryImpl(private val api: FeedbackApi) : FeedbackRepository {
    override suspend fun send(feedback: Feedback): ResultNet<Unit, FeedbackError> =
        try {
            api.send(feedback)
            ResultNet.Success(Unit)
        } catch (e: CancellationException) {
            throw e
        } catch (e: HttpStatusException) {
            ResultNet.Error(e.toFeedbackError())
        } catch (e: Exception) {
            ResultNet.Error(FeedbackError.Network(e.asNetworkError().toUiError()))
        }
}
