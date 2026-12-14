package bd.kmp.home.di

import bd.kmp.home.presentation.HomeViewModel
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val homeModule: Module = module {
    viewModel { HomeViewModel() }
}
