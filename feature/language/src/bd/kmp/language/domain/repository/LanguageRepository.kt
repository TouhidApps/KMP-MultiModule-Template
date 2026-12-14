package bd.kmp.language.domain.repository

import bd.kmp.common.localization.Language


interface LanguageRepository {
    fun getLanguage(): Language
    fun setLanguage(language: Language)
}

