package bd.kmp.auth.presentation.components

import bd.kmp.common.localization.Language

/** `terms` or `privacy` on the website. */
internal enum class LegalPage(val path: String) { Terms("terms"), Privacy("privacy") }

/**
 * The website's page for [page] in [language], without the site header and
 * footer (`?view=app`). English is the site's default language, so it has no
 * language segment (docs/features/legal.md).
 */
internal fun legalUrl(webUrl: String, language: Language, page: LegalPage): String {
    val segment = if (language == Language.EN) "" else language.name.lowercase() + "/"
    return "$webUrl$segment${page.path}?view=app"
}
