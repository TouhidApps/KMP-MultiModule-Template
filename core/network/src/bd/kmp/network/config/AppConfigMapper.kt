package bd.kmp.network.config

import bd.kmp.common.config.ConfigValue
import bd.kmp.common.config.RemoteConfigValues
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull

fun AppConfigDto.toDomain() = AppConfig(
    values = RemoteConfigValues(
        features = features,
        settings = settings.mapNotNull { (key, value) -> value.toConfigValue()?.let { key to it } }.toMap(),
    ),
    status = status?.takeUnless { it is JsonNull },
)

/** Null for a shape this app doesn't know, so a newer server never breaks it. */
private fun JsonElement.toConfigValue(): ConfigValue? = when (this) {
    is JsonNull -> null
    is JsonPrimitive -> when {
        isString -> ConfigValue.Text(content)
        booleanOrNull != null -> ConfigValue.Flag(booleanOrNull == true)
        else -> doubleOrNull?.let(ConfigValue::Number)
    }
    is JsonObject -> mapNotNull { (language, text) ->
        (text as? JsonPrimitive)?.takeIf { it.isString }?.let { language to it.content }
    }.toMap().takeIf { it.isNotEmpty() }?.let(ConfigValue::Translated)
    is JsonArray -> null
}
