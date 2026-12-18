package bd.kmp.notice

import bd.kmp.notice.presentation.banner.routeFor
import bd.kmp.ui.nav.Route
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class BannerRoutesTest {

    @Test
    fun knownScreensOpenTheirRoute() {
        assertEquals(Route.Settings, routeFor("settings"))
        assertEquals(Route.Profile, routeFor("profile"))
        assertEquals(Route.Notices, routeFor("notices"))
        assertEquals(Route.NoticeDetails("01a2"), routeFor("notices/01a2"))
        assertEquals(Route.Notification, routeFor("notifications"))
    }

    @Test
    fun unknownScreensOpenNothing() {
        assertNull(routeFor("plans/pro"))
        assertNull(routeFor("notices/"))
        assertNull(routeFor("notices/a/b"))
    }
}
