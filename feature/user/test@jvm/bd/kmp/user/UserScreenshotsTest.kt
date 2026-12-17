package bd.kmp.user

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.unit.Density
import androidx.compose.ui.use
import bd.kmp.common.localization.Strings
import bd.kmp.common.localization.StringsBn
import bd.kmp.common.localization.StringsEn
import bd.kmp.ui.nav.LocalStrings
import bd.kmp.ui.theme.AppTheme
import bd.kmp.user.domain.model.Profile
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.presentation.deleteaccount.DeleteAccountContent
import bd.kmp.user.presentation.deleteaccount.DeleteAccountState
import bd.kmp.user.presentation.email.ChangeEmailContent
import bd.kmp.user.presentation.email.ChangeEmailState
import bd.kmp.user.presentation.password.ChangePasswordContent
import bd.kmp.user.presentation.password.ChangePasswordState
import bd.kmp.user.presentation.profile.ProfileContent
import bd.kmp.user.presentation.profile.ProfileState
import java.io.File
import kotlin.test.Test

/**
 * Renders the profile screens to docs/screenshots/user/ (phone size, light
 * and dark). Runs only with SCREENSHOTS=1, so normal test runs write nothing:
 * `SCREENSHOTS=1 ./kotlin test -p jvm -m user`.
 */
class UserScreenshotsTest {

    /** Tests run in the module folder; the screenshots go to the repo root's docs/. */
    private val outDir = generateSequence(File(System.getProperty("user.dir")).absoluteFile) { it.parentFile }
        .first { it.resolve("project.yaml").exists() }
        .resolve("docs/screenshots/user")

    private val profile = Profile("u1", "sam@example.com", "Sam", hasPassword = true, photoUrl = null)

    @Test
    fun captureScreens() {
        if (System.getenv("SCREENSHOTS") != "1") return
        listOf(false to "light", true to "dark").forEach { (dark, mode) ->
            capture("profile-$mode", dark, StringsEn) { profile(StringsEn, ProfileState(isLoading = false, profile = profile)) }
            capture("change-password-$mode", dark, StringsEn) {
                ChangePasswordContent(
                    ChangePasswordState(current = "old one", error = UserError.InvalidField(UserField.NewPassword)),
                    StringsEn,
                ) {}
            }
            capture("change-email-$mode", dark, StringsEn) {
                ChangeEmailContent(ChangeEmailState(email = "new@example.com", code = "1234", codeSent = true), StringsEn) {}
            }
            capture("delete-account-$mode", dark, StringsEn) {
                DeleteAccountContent(DeleteAccountState(password = "secret"), StringsEn) {}
            }
        }
        capture("profile-editing-name-light", dark = false, StringsEn) {
            profile(StringsEn, ProfileState(isLoading = false, profile = profile, isEditingName = true, nameDraft = "Sam K"))
        }
        capture("set-password-bn-light", dark = false, StringsBn) {
            ChangePasswordContent(ChangePasswordState(hasPassword = false), StringsBn) {}
        }
        capture("delete-account-code-bn-light", dark = false, StringsBn) {
            DeleteAccountContent(DeleteAccountState(hasPassword = false), StringsBn) {}
        }
    }

    @Composable
    private fun profile(strings: Strings, state: ProfileState) {
        ProfileContent(state, profile, strings, onEvent = {}, onPickPhoto = {}, onOpen = {})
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
