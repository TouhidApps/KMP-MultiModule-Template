package bd.kmp.common.config

/** One public setting from remote config, typed as the server sends it. */
sealed interface ConfigValue {
    data class Flag(val on: Boolean) : ConfigValue
    data class Number(val value: Double) : ConfigValue
    data class Text(val value: String) : ConfigValue

    /** Language code → text. Languages with no text are left out. */
    data class Translated(val texts: Map<String, String>) : ConfigValue
}
