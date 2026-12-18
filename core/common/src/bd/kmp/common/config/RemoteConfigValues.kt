package bd.kmp.common.config

/** The settings key that names the language to fall back to. */
const val DEFAULT_LANGUAGE_KEY = "settings.default_language"

/** One loaded remote config: every switch's answer and the public settings, by key. */
data class RemoteConfigValues(
    val features: Map<String, Boolean> = emptyMap(),
    val settings: Map<String, ConfigValue> = emptyMap(),
)

/** Before any config ([this] is null) the switch's default; after, the server's answer or off. */
fun RemoteConfigValues?.isOn(switch: FeatureSwitch): Boolean =
    if (this == null) switch.defaultOn else features[switch.key] ?: false

/**
 * A text setting in [language], falling back to the default language and then
 * to any language. Null when missing, blank or not text: use the app's own text.
 */
fun RemoteConfigValues?.text(key: String, language: String): String? {
    val value = this?.settings?.get(key) ?: return null
    val text = when (value) {
        is ConfigValue.Text -> value.value
        is ConfigValue.Translated -> value.texts[language]
            ?: value.texts[(settings[DEFAULT_LANGUAGE_KEY] as? ConfigValue.Text)?.value]
            ?: value.texts.values.firstOrNull()
        is ConfigValue.Flag, is ConfigValue.Number -> null
    }
    return text?.takeIf { it.isNotBlank() }
}

/** A toggle setting, or [default] when it is missing or not a toggle. */
fun RemoteConfigValues?.flag(key: String, default: Boolean): Boolean =
    (this?.settings?.get(key) as? ConfigValue.Flag)?.on ?: default
