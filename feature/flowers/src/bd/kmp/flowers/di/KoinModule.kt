package bd.kmp.flowers.di

import bd.kmp.flowers.data.datasource.remote.api.FlowerListApi
import bd.kmp.flowers.data.datasource.remote.source.FlowerListSource
import bd.kmp.flowers.data.repository.FlowerListRepositoryImpl
import bd.kmp.flowers.domain.repository.FlowerListRepository
import bd.kmp.flowers.domain.usecase.GetFlowerByIdUseCase
import bd.kmp.flowers.domain.usecase.GetFlowersUseCase
import bd.kmp.flowers.presentation.flowerDetails.DetailsViewModel
import bd.kmp.flowers.presentation.flowerList.FlowerListViewModel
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
