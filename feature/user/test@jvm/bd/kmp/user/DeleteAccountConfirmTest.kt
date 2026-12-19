package bd.kmp.user

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import bd.kmp.common.localization.StringsEn
import bd.kmp.ui.nav.LocalStrings
import bd.kmp.user.presentation.deleteaccount.DeleteAccountContent
import bd.kmp.user.presentation.deleteaccount.DeleteAccountEvents
import bd.kmp.user.presentation.deleteaccount.DeleteAccountState
import kotlin.test.Test
import kotlin.test.assertEquals

@OptIn(ExperimentalTestApi::class)
class DeleteAccountConfirmTest {

    private val events = mutableListOf<DeleteAccountEvents>()

    @Test
    fun deletingAsksFirstAndOnlyDeletesOnConfirm() = runComposeUiTest {
        setContent {
            CompositionLocalProvider(LocalStrings provides StringsEn) {
                DeleteAccountContent(DeleteAccountState(password = "secret"), StringsEn) { events += it }
            }
        }

        onNodeWithText(StringsEn.deleteMyAccount).performClick()
        onNodeWithText(StringsEn.deleteAccountConfirmTitle).assertExists()
        assertEquals(emptyList<DeleteAccountEvents>(), events)

        // The dialog's button is the second one with this label.
        onAllNodes(hasText(StringsEn.deleteMyAccount) and hasClickAction())[1].performClick()
        assertEquals(listOf<DeleteAccountEvents>(DeleteAccountEvents.Delete), events)
        onNodeWithText(StringsEn.deleteAccountConfirmTitle).assertDoesNotExist()
    }

    @Test
    fun cancellingKeepsTheAccount() = runComposeUiTest {
        setContent {
            CompositionLocalProvider(LocalStrings provides StringsEn) {
                DeleteAccountContent(DeleteAccountState(password = "secret"), StringsEn) { events += it }
            }
        }

        onNodeWithText(StringsEn.deleteMyAccount).performClick()
        onNode(hasText(StringsEn.cancel) and hasClickAction()).performClick()

        assertEquals(emptyList<DeleteAccountEvents>(), events)
        onNodeWithText(StringsEn.deleteAccountConfirmTitle).assertDoesNotExist()
    }
}
