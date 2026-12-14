package bd.kmp.language.domain.usecase

import bd.kmp.common.localization.Language
import bd.kmp.language.domain.repository.LanguageRepository

class GetLanguageUseCase(
    private val repository: LanguageRepository
) {
    operator fun invoke(): Language = repository.getLanguage()
}

class SetLanguageUseCase(
    private val repository: LanguageRepository
) {
    operator fun invoke(language: Language) = repository.setLanguage(language)
}
