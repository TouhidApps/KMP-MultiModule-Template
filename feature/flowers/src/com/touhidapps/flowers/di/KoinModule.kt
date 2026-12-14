package com.touhidapps.flowers.di

import com.touhidapps.flowers.data.datasource.remote.api.FlowerListApi
import com.touhidapps.flowers.data.datasource.remote.source.FlowerListSource
import com.touhidapps.flowers.data.repository.FlowerListRepositoryImpl
import com.touhidapps.flowers.domain.repository.FlowerListRepository
import com.touhidapps.flowers.domain.usecase.GetFlowerByIdUseCase
import com.touhidapps.flowers.domain.usecase.GetFlowersUseCase
import com.touhidapps.flowers.presentation.flowerDetails.DetailsViewModel
import com.touhidapps.flowers.presentation.flowerList.FlowerListViewModel
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val flowersModule: Module = module {
    // data
    factory<FlowerListApi> { FlowerListSource(get()) }
    single<FlowerListRepository> { FlowerListRepositoryImpl(get()) } // shared cache for list + details

    // domain
    factory { GetFlowersUseCase(get()) }
    factory { GetFlowerByIdUseCase(get()) }

    // presentation: viewModel { } so each screen keeps one instance, cleared when it leaves the back stack
    viewModel { FlowerListViewModel(get()) }
    viewModel { (flowerId: Int) -> DetailsViewModel(flowerId, get()) }
}
