package bd.kmp.ui.dialog

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import kotlin.test.Test
import kotlin.test.assertEquals

@OptIn(ExperimentalTestApi::class)
class AppDialogsTest {

    private val calls = mutableListOf<String>()

    @Test
    fun confirmAndCancelEachCallTheirOwnAction() = runComposeUiTest {
        setContent {
            ConfirmDialog(
                title = "Open the website?",
                message = "This opens your browser.",
                confirmText = "Continue",
                onConfirm = { calls += "confirm" },
                onDismiss = { calls += "dismiss" },
            )
        }
        onNodeWithText("Open the website?").assertExists()
        onNodeWithText("Continue").performClick()
        onNodeWithText("Cancel").performClick()
        assertEquals(listOf("confirm", "dismiss"), calls)
    }

    @Test
    fun aDangerousConfirmSaysSoAndStillConfirms() = runComposeUiTest {
        setContent {
            ConfirmDialog(
                title = "Delete your account?",
                message = "It can't be undone.",
                confirmText = "Delete account",
                tone = DialogTone.Danger,
                onConfirm = { calls += "confirm" },
                onDismiss = { calls += "dismiss" },
            )
        }
        onNodeWithContentDescription("Warning").assertExists()
        onNodeWithText("Delete account").performClick()
        assertEquals(listOf("confirm"), calls)
    }

    @Test
    fun withoutADismissTextThereIsOneButton() = runComposeUiTest {
        setContent {
            ConfirmDialog(
                title = "Update required",
                message = "Update to go on.",
                confirmText = "Update now",
                dismissText = null,
                dismissible = false,
                onConfirm = {},
                onDismiss = {},
            )
        }
        onNodeWithText("Cancel").assertDoesNotExist()
    }

    @Test
    fun anInfoDialogClosesWithOk() = runComposeUiTest {
        setContent { InfoDialog(title = "Maintenance", message = "Back at 10:00.", onDismiss = { calls += "ok" }) }
        onNodeWithText("OK").performClick()
        assertEquals(listOf("ok"), calls)
    }

    @Test
    fun aChoiceNeedsASelectionThenReturnsIt() = runComposeUiTest {
        var chosen: String? = null
        setContent {
            ChoiceDialog(
                title = "Theme",
                choices = listOf(DialogChoice("light", "Light"), DialogChoice("dark", "Dark")),
                selected = null,
                onChoose = { chosen = it },
                onDismiss = { calls += "dismiss" },
            )
        }
        onNodeWithText("OK").assertIsNotEnabled()

        onNodeWithText("Dark").performClick()
        onNodeWithText("Dark").assertIsSelected()
        onNodeWithText("OK").assertIsEnabled().performClick()

        assertEquals("dark", chosen)
        assertEquals(emptyList(), calls)
    }

    @Test
    fun aChoiceStartsFromTheCurrentValueAndCancelKeepsIt() = runComposeUiTest {
        var chosen: String? = null
        setContent {
            ChoiceDialog(
                title = "Theme",
                choices = listOf(DialogChoice("light", "Light"), DialogChoice("dark", "Dark")),
                selected = "light",
                onChoose = { chosen = it },
                onDismiss = { calls += "dismiss" },
            )
        }
        onNodeWithText("Light").assertIsSelected()
        onNodeWithText("Dark").performClick()
        onNodeWithText("Cancel").performClick()

        assertEquals(null, chosen)
        assertEquals(listOf("dismiss"), calls)
    }
}
