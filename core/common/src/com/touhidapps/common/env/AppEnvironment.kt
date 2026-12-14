package com.touhidapps.common.env

/** The two environments every build targets. */
enum class EnvName { UAT, PROD }

/**
 * Everything that differs between UAT and PROD. Built from `config/<env>/` by
 * `scripts/use_env.py`, which writes [GeneratedEnvironment]. Read it through
 * Koin (`get<AppEnvironment>()`), never from [GeneratedEnvironment] directly
 * outside the composition root.
 */
data class AppEnvironment(
    val name: EnvName,
    /** API root, always ends with "/" so relative paths keep a "/uat/" prefix. */
    val baseUrl: String,
    /** Landing page root for legal pages, ends with "/". */
    val webUrl: String,
    val isDebug: Boolean,
    /** "1.1.1", from config/version.properties. */
    val versionName: String,
    /** 12, from config/version.properties. Sent to the app status endpoint. */
    val versionCode: Int,
    /** Null when config/<env>/supabase.properties is missing. */
    val supabaseUrl: String?,
    val supabasePublishableKey: String?,
) {
    val isProduction: Boolean get() = name == EnvName.PROD

    /** Appended to every visible app title: " (UAT)" in UAT, "" in PROD. */
    val titleSuffix: String get() = if (isProduction) "" else " (${name.name})"

    /** "v1.1.1 (UAT)" in UAT, "v1.1.1" in PROD. */
    val versionLabel: String get() = "v$versionName$titleSuffix"
}
