package bd.kmp.more.di

import bd.kmp.more.presentation.MoreViewModel
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val moreModule: Module = module {
    viewModel { MoreViewModel() }
}
