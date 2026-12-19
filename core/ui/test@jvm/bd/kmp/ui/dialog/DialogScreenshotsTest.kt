package bd.kmp.ui.dialog

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.Density
import bd.kmp.common.localization.Language
import bd.kmp.common.localization.Strings
import bd.kmp.common.localization.StringsBn
import bd.kmp.common.localization.StringsEn
import bd.kmp.ui.LocalizationManager
import bd.kmp.ui.nav.LocalStrings
import bd.kmp.ui.theme.AppTheme
import java.io.File
import javax.imageio.ImageIO
import kotlin.test.Test

/**
 * Renders the shared dialogs to docs/screenshots/dialogs/ (phone size, light
 * and dark). Runs only with SCREENSHOTS=1: `SCREENSHOTS=1 ./kotlin test -p jvm -m ui`.
 */
class DialogScreenshotsTest {

    private val outDir = generateSequence(File(System.getProperty("user.dir")).absoluteFile) { it.parentFile }
        .first { it.resolve("project.yaml").exists() }
        .resolve("docs/screenshots/dialogs")

    private val themes = listOf(Pair("light", LIGHT_SCHEME), Pair("dark", DARK_SCHEME))

    @Test
    fun captureDialogs() {
        if (System.getenv("SCREENSHOTS") != "1") return
        themes.forEach { (mode, scheme) ->
            capture("confirm-$mode", scheme, StringsEn) { strings ->
                ConfirmDialog(strings.alert, strings.thisWillOpenBrowserLink, strings.okContinue, {}, {})
            }
            capture("danger-$mode", scheme, StringsEn) { strings -> deleteAccount(strings) }
            capture("choice-$mode", scheme, StringsEn) { strings -> language(strings) }
        }
        capture("info-light", LIGHT_SCHEME, StringsEn) { strings ->
            InfoDialog(strings.maintenanceUpcomingTitle, strings.maintenanceUpcomingMessage("10:00", "11:00"), {})
        }
        // The dialogs' default buttons follow the app language, not only LocalStrings.
        LocalizationManager.updateLanguage(Language.BN)
        try {
            capture("danger-bn-light", LIGHT_SCHEME, StringsBn) { strings -> deleteAccount(strings) }
        } finally {
            LocalizationManager.updateLanguage(Language.EN)
        }
    }

    @Composable
    private fun deleteAccount(strings: Strings) = ConfirmDialog(
        title = strings.deleteAccountConfirmTitle,
        message = strings.deleteAccountWarning,
        confirmText = strings.deleteMyAccount,
        tone = DialogTone.Danger,
        onConfirm = {},
        onDismiss = {},
    )

    @Composable
    private fun language(strings: Strings) = ChoiceDialog(
        title = strings.language,
        choices = listOf(DialogChoice("en", "English"), DialogChoice("bn", "বাংলা")),
        selected = "en",
        onChoose = {},
        onDismiss = {},
    )

    /** Captures the dialog's own window, so the dimmed backdrop isn't drawn over it. */
    @OptIn(ExperimentalTestApi::class)
    private fun capture(name: String, scheme: Int, strings: Strings, content: @Composable (Strings) -> Unit) =
        runDesktopComposeUiTest(width = WIDTH, height = HEIGHT) {
            setContent {
                CompositionLocalProvider(LocalStrings provides strings, LocalDensity provides Density(DENSITY)) {
                    AppTheme(colorSchemeIndex = scheme) { content(strings) }
                }
            }
            mainClock.advanceTimeBy(SETTLED_MILLIS)
            val image = onNode(isDialog()).captureToImage().toAwtImage()
            outDir.mkdirs()
            ImageIO.write(image, "png", outDir.resolve("$name.png"))
        }

    private companion object {
        const val WIDTH = 1080
        const val HEIGHT = 2340
        const val DENSITY = 2.75f
        const val LIGHT_SCHEME = 0
        const val DARK_SCHEME = 1
        const val SETTLED_MILLIS = 2_000L
    }
}
