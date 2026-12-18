package bd.kmp.common.config

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class RemoteConfigValuesTest {

    private val chat = FeatureSwitch("chat.enabled", defaultOn = false)
    private val signUp = FeatureSwitches.SignUp

    @Test
    fun beforeAnyConfigEverySwitchUsesItsBuiltInDefault() {
        val nothing: RemoteConfigValues? = null
        assertTrue(nothing.isOn(signUp))
        assertFalse(nothing.isOn(chat))
    }

    @Test
    fun aLoadedConfigDecidesAndAMissingSwitchIsOff() {
        val values = RemoteConfigValues(features = mapOf("chat.enabled" to true))
        assertTrue(values.isOn(chat))
        assertFalse(values.isOn(signUp))
    }

    @Test
    fun signUpSwitchMatchesTheServerKey() {
        assertEquals("users.sign_up", signUp.key)
        assertTrue(signUp.defaultOn)
    }

    @Test
    fun translatedTextPicksTheLanguageThenTheDefaultLanguage() {
        val values = RemoteConfigValues(
            settings = mapOf(
                "settings.default_language" to ConfigValue.Text("en"),
                "settings.about_text" to ConfigValue.Translated(mapOf("en" to "Find flowers", "bn" to "ফুল খুঁজুন")),
                "settings.disclaimer" to ConfigValue.Translated(mapOf("en" to "Read this")),
            ),
        )
        assertEquals("ফুল খুঁজুন", values.text("settings.about_text", language = "bn"))
        assertEquals("Read this", values.text("settings.disclaimer", language = "bn"))
    }

    @Test
    fun plainTextIsTheSameInEveryLanguageAndBlankOrMissingIsNull() {
        val values = RemoteConfigValues(
            settings = mapOf(
                "settings.company_name" to ConfigValue.Text("Acme Ltd"),
                "settings.website_url" to ConfigValue.Text(""),
                "settings.show_disclaimer" to ConfigValue.Flag(true),
            ),
        )
        assertEquals("Acme Ltd", values.text("settings.company_name", language = "bn"))
        assertNull(values.text("settings.website_url", language = "en"))
        assertNull(values.text("settings.unknown", language = "en"))
        assertNull(values.text("settings.show_disclaimer", language = "en"))
    }

    @Test
    fun flagReadsTogglesAndFallsBackForAnythingElse() {
        val values = RemoteConfigValues(
            settings = mapOf(
                "settings.show_disclaimer" to ConfigValue.Flag(true),
                "settings.company_name" to ConfigValue.Text("Acme Ltd"),
            ),
        )
        assertTrue(values.flag("settings.show_disclaimer", default = false))
        assertFalse(values.flag("settings.company_name", default = false))
        assertTrue(null.flag("settings.show_disclaimer", default = true))
    }

    @Test
    fun observingASwitchFollowsNewConfigs() = runTest {
        val config = object : RemoteConfig {
            val flow = MutableStateFlow<RemoteConfigValues?>(null)
            override val values: StateFlow<RemoteConfigValues?> = flow
        }
        assertTrue(config.observe(signUp).first())
        config.flow.value = RemoteConfigValues(features = mapOf("users.sign_up" to false))
        assertFalse(config.observe(signUp).first())
        assertFalse(config.isOn(signUp))
    }
}
