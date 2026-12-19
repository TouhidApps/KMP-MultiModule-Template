package bd.kmp.ui.nav

import bd.kmp.ui.analytics.analyticsName
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class RouteAnalyticsTest {

    private val routes = listOf(
        Route.Home, Route.Language, Route.FlowerList, Route.FlowerDetails(1), Route.About, Route.AboutNext(),
        Route.More, Route.Settings, Route.Notification, Route.Notices, Route.NoticeDetails("n1"), Route.Help,
        Route.Feedback, Route.SignIn, Route.SignUp, Route.EmailCode("a@b.c"), Route.Profile,
        Route.ChangePassword(), Route.ChangeEmail, Route.DeleteAccount(),
    )

    @Test
    fun everyScreenHasASnakeCaseNameOfItsOwn() {
        val names = routes.mapNotNull { it.analyticsName }
        assertEquals(routes.size, names.size)
        assertEquals(names.size, names.toSet().size)
        names.forEach { assertTrue(Regex("^[a-z][a-z0-9_]{0,79}$").matches(it), it) }
    }

    @Test
    fun namesNeverCarryAnId() {
        assertEquals("notice_details", Route.NoticeDetails("n1").analyticsName)
        assertEquals("email_code", Route.EmailCode("sam@example.com").analyticsName)
    }

    @Test
    fun goingBackIsNotAScreen() {
        assertEquals(null, Route.Back.analyticsName)
    }
}
