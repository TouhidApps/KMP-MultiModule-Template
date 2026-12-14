package bd.kmp.ui.error

import bd.kmp.common.error.UiError
import bd.kmp.common.localization.StringsEn
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class UiErrorTextTest {

    @Test
    fun everyErrorHasItsOwnText() {
        val texts = UiError.entries.map { StringsEn.message(it) }
        assertTrue(texts.all { it.isNotBlank() })
        assertEquals(StringsEn.errorOffline, StringsEn.message(UiError.Offline))
    }
}
