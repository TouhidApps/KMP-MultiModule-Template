package bd.kmp.notice.domain.repository

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notice.domain.model.Notice

interface NoticeRepository {
    /** The notices saved last time that are still live; null when none were saved. */
    fun saved(): List<Notice>?

    /** The notices live now, most important first. */
    suspend fun notices(): ResultNet<List<Notice>, NetworkError>

    /** A notice from the last successful [notices] (or the saved ones), if it was there. */
    fun cached(id: String): Notice?
}
