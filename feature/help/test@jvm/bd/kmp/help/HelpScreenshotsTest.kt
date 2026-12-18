package bd.kmp.help

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import androidx.compose.ui.use
import bd.kmp.common.error.UiError
import bd.kmp.common.localization.Strings
import bd.kmp.common.localization.StringsBn
import bd.kmp.common.localization.StringsEn
import bd.kmp.help.domain.model.Faq
import bd.kmp.help.domain.model.FeedbackCategory
import bd.kmp.help.domain.model.FeedbackField
import bd.kmp.help.domain.model.Screenshot
import bd.kmp.help.presentation.faq.FaqContent
import bd.kmp.help.presentation.faq.FaqState
import bd.kmp.help.presentation.feedback.FeedbackContent
import bd.kmp.help.presentation.feedback.FeedbackState
import bd.kmp.ui.nav.LocalStrings
import bd.kmp.ui.theme.AppTheme
import java.io.File
import kotlin.test.Test

/**
 * Renders help to docs/screenshots/help/.
 * Runs only with SCREENSHOTS=1: `SCREENSHOTS=1 ./kotlin test -p jvm -m help`.
 */
class HelpScreenshotsTest {

    private val outDir = generateSequence(File(System.getProperty("user.dir")).absoluteFile) { it.parentFile }
        .first { it.resolve("project.yaml").exists() }
        .resolve("docs/screenshots/help")

    private val faqs = listOf(
        Faq("f1", "Is the app free?", "Yes. Every feature is free; there are **no ads**."),
        Faq("f2", "Can I use it offline?", "Most screens show what they loaded last.\n\n- Notices\n- Your profile"),
        Faq("f3", "How do I delete my account?", "Open *More → Account → Edit profile → Delete account*."),
    )

    private val filled = FeedbackState(
        category = FeedbackCategory.Bug,
        message = "The notices list stays empty after I switch the language.",
        email = "sam@example.com",
        screenshot = Screenshot("image.jpg", ByteArray(231 * 1024)),
        askEmail = true,
    )

    @Test
    fun capture() {
        if (System.getenv("SCREENSHOTS") != "1") return
        listOf(false to "light", true to "dark").forEach { (dark, mode) ->
            capture("faqs-$mode", dark, StringsEn) { FaqContent(FaqState(faqs = faqs, openId = "f2"), StringsEn, {}, {}) }
            capture("feedback-$mode", dark, StringsEn) { FeedbackContent(filled, StringsEn, {}, {}, {}) }
        }
        capture("feedback-errors-light", dark = false, StringsEn) {
            FeedbackContent(
                FeedbackState(message = "Hi", askEmail = true, fieldError = FeedbackField.Category),
                StringsEn, {}, {}, {},
            )
        }
        capture("feedback-offline-light", dark = false, StringsEn) {
            FeedbackContent(filled.copy(screenshot = null, error = UiError.Offline), StringsEn, {}, {}, {})
        }
        capture("feedback-sent-light", dark = false, StringsEn) { FeedbackContent(FeedbackState(sent = true), StringsEn, {}, {}, {}) }
        capture("feedback-bn-light", dark = false, StringsBn) {
            FeedbackContent(FeedbackState(askEmail = true), StringsBn, {}, {}, {})
        }
        capture("faqs-offline-light", dark = false, StringsEn) {
            FaqContent(FaqState(error = UiError.Offline), StringsEn, {}, {})
        }
    }

    private fun capture(name: String, dark: Boolean, strings: Strings, content: @Composable () -> Unit) {
        ImageComposeScene(width = WIDTH, height = HEIGHT, density = Density(DENSITY)) {
            CompositionLocalProvider(LocalStrings provides strings) {
                AppTheme(colorSchemeIndex = if (dark) 1 else 0) {
                    Surface(color = MaterialTheme.colorScheme.background, modifier = Modifier.fillMaxSize()) { content() }
                }
            }
        }.use { scene ->
            val png = scene.render().encodeToData()?.bytes ?: return
            outDir.mkdirs()
            outDir.resolve("$name.png").writeBytes(png)
        }
    }

    private companion object {
        const val WIDTH = 1080
        const val HEIGHT = 2340
        const val DENSITY = 2.75f
    }
}
