package com.touhidapps.language.presentation

import com.touhidapps.common.localization.Language

sealed interface LanguageEvents {
    data class LanguageSelected(val language: Language) : LanguageEvents
}
