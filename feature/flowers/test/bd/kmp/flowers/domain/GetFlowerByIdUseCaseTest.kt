package bd.kmp.flowers.domain

import bd.kmp.flowers.domain.usecase.GetFlowerByIdUseCase
import bd.kmp.flowers.domain.usecase.GetFlowersUseCase
import bd.kmp.flowers.fakes.FakeFlowerListRepository
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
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
