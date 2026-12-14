package com.touhidapps.ui.nav

import com.touhidapps.common.localization.StringsBn
import com.touhidapps.common.localization.StringsEn
import kotlin.test.Test
import kotlin.test.assertEquals

class RouteTitleTest {

    @Test
    fun titlesComeFromStrings() {
        assertEquals(StringsEn.appName, Route.Home.screenTitle(StringsEn))
        assertEquals(StringsEn.flowerList, Route.FlowerList.screenTitle(StringsEn))
        assertEquals(StringsBn.flowerDetails, Route.FlowerDetails(1).screenTitle(StringsBn))
        assertEquals(StringsEn.settings, Route.Settings.screenTitle(StringsEn))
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
