package bd.kmp.auth

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.unit.Density
import androidx.compose.ui.use
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.auth.domain.model.SocialProvider
import bd.kmp.auth.presentation.code.EmailCodeContent
import bd.kmp.auth.presentation.code.EmailCodeState
import bd.kmp.auth.presentation.signin.SignInContent
import bd.kmp.auth.presentation.signin.SignInState
import bd.kmp.auth.presentation.signup.SignUpContent
import bd.kmp.auth.presentation.signup.SignUpState
import bd.kmp.common.localization.Strings
import bd.kmp.common.localization.StringsBn
import bd.kmp.common.localization.StringsEn
import bd.kmp.ui.nav.LocalStrings
import bd.kmp.ui.theme.AppTheme
import java.io.File
import kotlin.test.Test

/**
 * Renders the sign-in forms to docs/screenshots/auth/ (phone size, light and
 * dark). Runs only with SCREENSHOTS=1, so normal test runs write nothing:
 * `SCREENSHOTS=1 ./kotlin test -p jvm -m auth`.
 */
class AuthScreenshotsTest {

    /** Tests run in the module folder; the screenshots go to the repo root's docs/. */
    private val outDir = generateSequence(File(System.getProperty("user.dir")).absoluteFile) { it.parentFile }
        .first { it.resolve("project.yaml").exists() }
        .resolve("docs/screenshots/auth")

    @Test
    fun captureForms() {
        if (System.getenv("SCREENSHOTS") != "1") return
        val signIn = SignInState(
            isCheckingSession = false,
            email = "sam@example.com",
            password = "password1",
            providers = listOf(SocialProvider.Google, SocialProvider.Apple),
            error = AuthError.InvalidCredentials,
        )
        listOf(false to "light", true to "dark").forEach { (dark, mode) ->
            capture("sign-in-$mode", dark, StringsEn) {
                SignInContent(signIn, StringsEn, onEvent = {}, onForgotPassword = {}, onCreateAccount = {})
            }
            capture("sign-up-$mode", dark, StringsEn) {
                SignUpContent(
                    SignUpState(email = "sam@example", error = AuthError.InvalidField(AuthField.Email)),
                    StringsEn, onEvent = {}, onOpenLegal = {}, onSignIn = {},
                )
            }
            capture("email-code-$mode", dark, StringsEn) {
                EmailCodeContent(EmailCodeState(email = "sam@example.com", code = "1234", codeSent = true), StringsEn) {}
            }
        }
        capture("sign-in-sign-ups-closed-light", dark = false, StringsEn) {
            SignInContent(
                SignInState(isCheckingSession = false, canSignUp = false),
                StringsEn, onEvent = {}, onForgotPassword = {}, onCreateAccount = {},
            )
        }
        capture("sign-up-bn-light", dark = false, StringsBn) {
            SignUpContent(SignUpState(acceptedTerms = true), StringsBn, onEvent = {}, onOpenLegal = {}, onSignIn = {})
        }
    }

    private fun capture(name: String, dark: Boolean, strings: Strings, content: @Composable () -> Unit) {
        ImageComposeScene(width = WIDTH, height = HEIGHT, density = Density(DENSITY)) {
            CompositionLocalProvider(LocalStrings provides strings) {
                AppTheme(colorSchemeIndex = if (dark) DARK_SCHEME else LIGHT_SCHEME) {
                    Surface(color = MaterialTheme.colorScheme.background) { content() }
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
        const val LIGHT_SCHEME = 0
        const val DARK_SCHEME = 1
    }
}
