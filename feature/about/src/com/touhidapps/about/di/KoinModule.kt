package com.touhidapps.about.di

import com.touhidapps.about.presentation.AboutViewModel
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val aboutModule: Module = module {
    viewModel { AboutViewModel() }
}
