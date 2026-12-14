package bd.kmp.appstatus.domain.repository

import bd.kmp.appstatus.domain.model.AppStatus
import bd.kmp.appstatus.domain.model.SoftUpdateSnooze

/** Snooze, dismissed notices and the last good status, kept across launches. */
interface AppStatusLocalStore {
    suspend fun cachedStatus(): AppStatus?
    suspend fun saveStatus(status: AppStatus)
    suspend fun snooze(): SoftUpdateSnooze?
    suspend fun saveSnooze(snooze: SoftUpdateSnooze)
    suspend fun dismissedNoticeIds(): Set<String>
    suspend fun dismissNotice(id: String)
}
