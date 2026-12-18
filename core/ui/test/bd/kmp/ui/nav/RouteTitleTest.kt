package bd.kmp.ui.nav

import bd.kmp.common.localization.StringsBn
import bd.kmp.common.localization.StringsEn
import kotlin.test.Test
import kotlin.test.assertEquals

class RouteTitleTest {

    @Test
    fun titlesComeFromStrings() {
        assertEquals(StringsEn.appName, Route.Home.screenTitle(StringsEn))
        assertEquals(StringsEn.flowerList, Route.FlowerList.screenTitle(StringsEn))
        assertEquals(StringsBn.flowerDetails, Route.FlowerDetails(1).screenTitle(StringsBn))
        assertEquals(StringsEn.settings, Route.Settings.screenTitle(StringsEn))
        assertEquals(StringsEn.account, Route.SignIn.screenTitle(StringsEn))
        assertEquals(StringsBn.createAccount, Route.SignUp.screenTitle(StringsBn))
        assertEquals(StringsEn.signInWithCode, Route.EmailCode().screenTitle(StringsEn))
        assertEquals(StringsEn.notices, Route.Notices.screenTitle(StringsEn))
        assertEquals(StringsBn.help, Route.Help.screenTitle(StringsBn))
        assertEquals(StringsEn.sendFeedback, Route.Feedback.screenTitle(StringsEn))
        assertEquals(StringsBn.notice, Route.NoticeDetails("n1").screenTitle(StringsBn))
    }

    @Test
    fun aboutNextUsesTheTitleItWasOpenedWith() {
        val route = Route.AboutNext(Route.AboutNext.Data(title = "Licenses"))
        assertEquals("Licenses", route.screenTitle(StringsEn))
    }

    @Test
    fun emptyBackStackFallsBackToAppName() {
        assertEquals(StringsEn.appName, null.screenTitle(StringsEn))
    }
}
