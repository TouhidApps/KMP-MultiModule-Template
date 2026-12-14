package com.touhidapps.more.di

import com.touhidapps.more.presentation.MoreViewModel
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val moreModule: Module = module {
    viewModel { MoreViewModel() }
}
