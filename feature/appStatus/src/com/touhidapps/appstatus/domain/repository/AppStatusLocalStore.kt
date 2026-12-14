package com.touhidapps.appstatus.domain.repository

import com.touhidapps.appstatus.domain.model.AppStatus
import com.touhidapps.appstatus.domain.model.SoftUpdateSnooze

/** Snooze, dismissed notices and the last good status, kept across launches. */
interface AppStatusLocalStore {
    suspend fun cachedStatus(): AppStatus?
    suspend fun saveStatus(status: AppStatus)
    suspend fun snooze(): SoftUpdateSnooze?
    suspend fun saveSnooze(snooze: SoftUpdateSnooze)
    suspend fun dismissedNoticeIds(): Set<String>
    suspend fun dismissNotice(id: String)
}
