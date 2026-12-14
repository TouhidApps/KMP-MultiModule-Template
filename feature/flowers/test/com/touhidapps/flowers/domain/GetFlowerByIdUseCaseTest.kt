package com.touhidapps.flowers.domain

import com.touhidapps.flowers.domain.usecase.GetFlowerByIdUseCase
import com.touhidapps.flowers.domain.usecase.GetFlowersUseCase
import com.touhidapps.flowers.fakes.FakeFlowerListRepository
import com.touhidapps.network.NetworkError
import com.touhidapps.network.ResultNet
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertIs

class FlowerUseCasesTest {

    @Test
    fun getFlowersPassesTheRepositoryResultThrough() = runTest {
        assertIs<ResultNet.Success<*>>(GetFlowersUseCase(FakeFlowerListRepository())())
    }

    @Test
    fun getFlowerByIdReturnsNotFoundForAnUnknownId() = runTest {
        val result = GetFlowerByIdUseCase(FakeFlowerListRepository())(42)
        assertIs<NetworkError.NotFound>(assertIs<ResultNet.Error<NetworkError>>(result).error)
    }
}
