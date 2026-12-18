package bd.kmp.notification

import bd.kmp.notification.domain.PushActions
import bd.kmp.notification.domain.model.AppPage
import bd.kmp.notification.domain.model.PushAction
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class PushActionsTest {

    private fun action(type: String?, target: String? = null, params: Map<String, String> = emptyMap(), url: String? = null) =
        PushActions.from(type, target, params, url)

    @Test
    fun defaultOpensTheList() {
        assertEquals(PushAction.OpenList, action("default"))
    }

    @Test
    fun deeplinkOpensAKnownPage() {
        assertEquals(PushAction.OpenPage(AppPage.Profile), action("deeplink", "profile"))
        assertEquals(PushAction.OpenPage(AppPage.Home), action("deeplink", "home"))
        assertEquals(PushAction.OpenPage(AppPage.Notices), action("deeplink", "notices"))
        assertEquals(PushAction.OpenPage(AppPage.Settings), action("deeplink", "settings"))
        assertEquals(PushAction.OpenPage(AppPage.More), action("deeplink", "more"))
    }

    @Test
    fun aNoticeNeedsASafeId() {
        assertEquals(
            PushAction.OpenPage(AppPage.NoticeDetails, param = "0190a0a0"),
            action("deeplink", "notice_details", mapOf("id" to "0190a0a0")),
        )
        assertEquals(PushAction.OpenList, action("deeplink", "notice_details"))
        assertEquals(PushAction.OpenList, action("deeplink", "notice_details", mapOf("id" to "../../x")))
    }

    @Test
    fun unknownPagesAndTypesOpenTheList() {
        assertEquals(PushAction.OpenList, action("deeplink", "wallet"))
        assertEquals(PushAction.OpenList, action("deeplink"))
        assertEquals(PushAction.OpenList, action("teleport"))
        assertEquals(PushAction.OpenList, action(null))
    }

    @Test
    fun appUpdateNeverTakesAUrlFromThePush() {
        assertEquals(PushAction.UpdateApp, action("app_update", url = "https://evil.test"))
    }

    @Test
    fun webLinksMustBeHttps() {
        assertEquals(PushAction.OpenWeb("https://abc.com/offer"), action("web_url", url = "https://abc.com/offer"))
        assertEquals(PushAction.OpenList, action("web_url", url = "http://abc.com/offer"))
        assertEquals(PushAction.OpenList, action("web_url", url = "javascript:alert(1)"))
        assertEquals(PushAction.OpenList, action("web_url", url = "https://user@abc.com/"))
        assertEquals(PushAction.OpenList, action("web_url", url = "https://abc.com/a b"))
        assertEquals(PushAction.OpenList, action("web_url"))
    }

    @Test
    fun tappedPushDataIsParsed() {
        val tapped = PushActions.fromPushData(
            mapOf(
                "push_id" to "0193a5b2-7c1d-7e8f-9a0b-1c2d3e4f5a6b",
                "type" to "deeplink",
                "target" to "notice_details",
                "params" to """{"id":"42"}""",
            ),
        )
        assertEquals("0193a5b2-7c1d-7e8f-9a0b-1c2d3e4f5a6b", tapped?.pushId)
        assertEquals(PushAction.OpenPage(AppPage.NoticeDetails, "42"), tapped?.action)
    }

    @Test
    fun pushDataWithoutAValidIdIsNotOurs() {
        assertNull(PushActions.fromPushData(mapOf("type" to "default")))
        assertNull(PushActions.fromPushData(mapOf("push_id" to "not-a-uuid", "type" to "default")))
    }

    @Test
    fun brokenParamsFallBackToTheList() {
        val tapped = PushActions.fromPushData(
            mapOf(
                "push_id" to "0193a5b2-7c1d-7e8f-9a0b-1c2d3e4f5a6b",
                "type" to "deeplink",
                "target" to "notice_details",
                "params" to "{oops",
            ),
        )
        assertEquals(PushAction.OpenList, tapped?.action)
    }
}
