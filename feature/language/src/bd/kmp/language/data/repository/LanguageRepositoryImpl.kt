package bd.kmp.language.data.repository

import bd.kmp.language.domain.repository.LanguageRepository
import bd.kmp.preferences.AppSettings
import bd.kmp.common.localization.Language

class LanguageRepositoryImpl(
    private val appSettings: AppSettings
) : LanguageRepository {

    private val LANG = "lang"

    override fun getLanguage(): Language {
        val saved = appSettings.getString(LANG, Language.EN.name)
        return Language.entries.firstOrNull { it.name == saved } ?: Language.EN
    }

    override fun setLanguage(language: Language) {
        appSettings.putString(LANG, language.name)
    }

}