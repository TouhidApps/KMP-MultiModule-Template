package bd.kmp.about.di

import bd.kmp.about.presentation.AboutViewModel
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val aboutModule: Module = module {
    viewModel { AboutViewModel() }
}
