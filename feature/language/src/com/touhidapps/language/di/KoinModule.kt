package com.touhidapps.language.di

import com.touhidapps.language.data.repository.LanguageRepositoryImpl
import com.touhidapps.language.domain.repository.LanguageRepository
import com.touhidapps.language.domain.usecase.GetLanguageUseCase
import com.touhidapps.language.domain.usecase.SetLanguageUseCase
import com.touhidapps.language.presentation.LanguageViewModel
import com.touhidapps.preferences.AppSettings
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
