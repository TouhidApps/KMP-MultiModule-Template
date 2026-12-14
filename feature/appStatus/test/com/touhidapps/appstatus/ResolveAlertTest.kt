package com.touhidapps.appstatus

import com.touhidapps.appstatus.domain.model.AppAlert
import com.touhidapps.appstatus.domain.model.MaintenancePhase
import com.touhidapps.appstatus.domain.model.SoftUpdateSnooze
import com.touhidapps.appstatus.domain.model.UpdateType
import com.touhidapps.appstatus.domain.usecase.ResolveAlert
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.time.Duration.Companion.hours

class ResolveAlertTest {

    private val resolve = ResolveAlert()

    @Test
    fun nullStatusIsNone() {
        assertEquals(AppAlert.None, resolve(null, null, emptySet(), T0))
    }

    @Test
    fun activeMaintenanceBeatsForceUpdate() {
        val s = status(update(UpdateType.FORCE), maintenance(MaintenancePhase.ACTIVE))
        assertIs<AppAlert.MaintenanceActive>(resolve(s, null, emptySet(), T0))
    }

    @Test
    fun forceUpdateIgnoresASnooze() {
        val snooze = SoftUpdateSnooze(build = 99, until = T0 + 10.hours)
        assertIs<AppAlert.ForceUpdate>(resolve(status(update(UpdateType.FORCE)), snooze, emptySet(), T0))
    }

    @Test
    fun forceUpdateBeatsAnUpcomingNotice() {
        val s = status(update(UpdateType.FORCE), maintenance(MaintenancePhase.UPCOMING))
        assertIs<AppAlert.ForceUpdate>(resolve(s, null, emptySet(), T0))
    }

    @Test
    fun upcomingNoticeShowsUntilDismissed() {
        val s = status(maintenance = maintenance(MaintenancePhase.UPCOMING, id = "w1"))
        assertIs<AppAlert.MaintenanceUpcoming>(resolve(s, null, emptySet(), T0))
        assertEquals(AppAlert.None, resolve(s, null, setOf("w1"), T0))
    }

    @Test
    fun upcomingNoticeBeatsSoftUpdate() {
        val s = status(update(UpdateType.SOFT), maintenance(MaintenancePhase.UPCOMING))
        assertIs<AppAlert.MaintenanceUpcoming>(resolve(s, null, emptySet(), T0))
    }

    @Test
    fun softUpdateHiddenWhileSnoozedForTheSameBuild() {
        val s = status(update(UpdateType.SOFT, latestBuild = 15))
        val snooze = SoftUpdateSnooze(build = 15, until = T0 + 24.hours)
        assertEquals(AppAlert.None, resolve(s, snooze, emptySet(), T0 + 1.hours))
        assertIs<AppAlert.SoftUpdate>(resolve(s, snooze, emptySet(), T0 + 25.hours))
    }

    @Test
    fun newerBuildShowsSoftUpdateAgainAtOnce() {
        val s = status(update(UpdateType.SOFT, latestBuild = 16))
        val snooze = SoftUpdateSnooze(build = 15, until = T0 + 24.hours)
        assertIs<AppAlert.SoftUpdate>(resolve(s, snooze, emptySet(), T0 + 1.hours))
    }

    @Test
    fun maintenanceThatHasEndedIsIgnored() {
        val s = status(maintenance = maintenance(MaintenancePhase.ACTIVE, endsAt = T0 + 1.hours))
        assertEquals(AppAlert.None, resolve(s, null, emptySet(), T0 + 2.hours))
    }
}
