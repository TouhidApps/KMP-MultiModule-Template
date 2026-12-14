package bd.kmp.language.di

import bd.kmp.language.data.repository.LanguageRepositoryImpl
import bd.kmp.language.domain.repository.LanguageRepository
import bd.kmp.language.domain.usecase.GetLanguageUseCase
import bd.kmp.language.domain.usecase.SetLanguageUseCase
import bd.kmp.language.presentation.LanguageViewModel
import bd.kmp.preferences.AppSettings
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val languageModule: Module = module {
    single { AppSettings }
    factory<LanguageRepository> { LanguageRepositoryImpl(get()) }
    factory { GetLanguageUseCase(get()) }
    factory { SetLanguageUseCase(get()) }

    viewModel { LanguageViewModel(get(), get()) }
}
