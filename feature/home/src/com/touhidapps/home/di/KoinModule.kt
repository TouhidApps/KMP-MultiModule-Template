package com.touhidapps.home.di

import com.touhidapps.home.presentation.HomeViewModel
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val homeModule: Module = module {
    viewModel { HomeViewModel() }
}
