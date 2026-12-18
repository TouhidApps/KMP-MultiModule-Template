package bd.kmp.notice.domain.usecase

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.cache.savedThenFresh
import bd.kmp.network.map
import bd.kmp.notice.domain.model.Notice
import bd.kmp.notice.domain.repository.DismissedNotices
import bd.kmp.notice.domain.repository.NoticeRepository
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map

/** The saved notices first (if any), then the server's. */
class GetNoticesUseCase(private val repository: NoticeRepository) {
    operator fun invoke(): Flow<ResultNet<List<Notice>, NetworkError>> =
        savedThenFresh(repository::saved, repository::notices)
}

/** One notice: from the last list, else from a new one (a push can open it first). Null when it has ended. */
class GetNoticeUseCase(private val repository: NoticeRepository) {
    suspend operator fun invoke(id: String): ResultNet<Notice?, NetworkError> =
        repository.cached(id)?.let { ResultNet.Success(it) }
            ?: repository.notices().map { notices -> notices.firstOrNull { it.id == id } }
}

/** The notice for the home card: the first one not closed. Notices that can't be closed always show. */
class GetHomeNoticeUseCase(
    private val repository: NoticeRepository,
    private val dismissed: DismissedNotices,
) {
    operator fun invoke(): Flow<ResultNet<Notice?, NetworkError>> =
        savedThenFresh(repository::saved, repository::notices).map { result ->
            val closed = dismissed.ids()
            result.map { notices -> notices.firstOrNull { !it.dismissible || it.id !in closed } }
        }
}

class DismissNoticeUseCase(private val dismissed: DismissedNotices) {
    operator fun invoke(notice: Notice) {
        if (notice.dismissible) dismissed.dismiss(notice.id)
    }
}
