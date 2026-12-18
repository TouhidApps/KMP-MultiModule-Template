package bd.kmp.notice.data.repository

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.requireData
import bd.kmp.network.safeApiCall
import bd.kmp.notice.data.api.NoticeApi
import bd.kmp.notice.data.mapper.toDomainOrNull
import bd.kmp.notice.domain.model.Notice
import bd.kmp.notice.domain.repository.NoticeRepository

/** One instance for the app: the list, the home card and a notice's page share the last answer. */
class NoticeRepositoryImpl(private val api: NoticeApi) : NoticeRepository {

    private var last: List<Notice> = emptyList()

    override suspend fun notices(): ResultNet<List<Notice>, NetworkError> = safeApiCall {
        api.notices().requireData().items.mapNotNull { it.toDomainOrNull() }.also { last = it }
    }

    override fun cached(id: String): Notice? = last.firstOrNull { it.id == id }
}
