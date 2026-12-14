package com.touhidapps.kmp.feature.alertwelcome

import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val alertWelcomeModule: Module = module {
    viewModel { WelcomeAlertViewModel(get()) }
}
