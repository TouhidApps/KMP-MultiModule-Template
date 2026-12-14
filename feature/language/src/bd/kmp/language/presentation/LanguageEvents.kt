package bd.kmp.language.presentation

import bd.kmp.common.localization.Language

sealed interface LanguageEvents {
    data class LanguageSelected(val language: Language) : LanguageEvents
}
