package bd.kmp.notification

import bd.kmp.notification.domain.model.AppPage
import bd.kmp.notification.presentation.components.route
import bd.kmp.ui.nav.Route
import kotlin.test.Test
import kotlin.test.assertEquals

class PushRoutesTest {

    @Test
    fun noticePushesOpenNotices() {
        assertEquals(Route.Notices, AppPage.Notices.route(null))
        assertEquals(Route.NoticeDetails("01a2"), AppPage.NoticeDetails.route("01a2"))
        assertEquals(Route.Notices, AppPage.NoticeDetails.route(null))
    }

    @Test
    fun otherPagesOpenTheirScreen() {
        assertEquals(Route.Home, AppPage.Home.route(null))
        assertEquals(Route.Profile, AppPage.Profile.route(null))
        assertEquals(Route.Settings, AppPage.Settings.route(null))
        assertEquals(Route.More, AppPage.More.route(null))
    }
}
