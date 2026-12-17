package bd.kmp.auth

import bd.kmp.auth.presentation.components.LegalPage
import bd.kmp.auth.presentation.components.legalUrl
import bd.kmp.common.localization.Language
import kotlin.test.Test
import kotlin.test.assertEquals

class LegalLinksTest {

    @Test
    fun linksOpenTheAppViewInTheAppsLanguage() {
        assertEquals(
            "https://example.com/uat/terms?view=app",
            legalUrl("https://example.com/uat/", Language.EN, LegalPage.Terms),
        )
        assertEquals(
            "https://example.com/bn/privacy?view=app",
            legalUrl("https://example.com/", Language.BN, LegalPage.Privacy),
        )
    }
}
