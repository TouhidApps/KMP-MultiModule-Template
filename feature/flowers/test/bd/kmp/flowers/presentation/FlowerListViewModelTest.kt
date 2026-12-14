package bd.kmp.flowers.presentation

import app.cash.turbine.test
import bd.kmp.common.error.UiError
import bd.kmp.flowers.domain.usecase.GetFlowersUseCase
import bd.kmp.flowers.fakes.FakeFlowerListRepository
import bd.kmp.flowers.presentation.flowerList.FlowerListActions
import bd.kmp.flowers.presentation.flowerList.FlowerListEvents
import bd.kmp.flowers.presentation.flowerList.FlowerListViewModel
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull

class FlowerListViewModelTest : ViewModelTest() {

    @Test
    fun loadsFlowersOnStart() = runTest {
        val viewModel = FlowerListViewModel(GetFlowersUseCase(FakeFlowerListRepository()))
        val state = viewModel.state.value
        assertFalse(state.isLoading)
        assertEquals(listOf("Rose"), state.flowers.map { it.name })
        assertNull(state.error)
    }

    @Test
    fun failureShowsATypedErrorNotARawMessage() = runTest {
        val repository = FakeFlowerListRepository(ResultNet.Error(NetworkError.NoInternet()))
        val viewModel = FlowerListViewModel(GetFlowersUseCase(repository))
        assertEquals(UiError.Offline, viewModel.state.value.error)
        assertEquals(emptyList(), viewModel.state.value.flowers)
    }

    @Test
    fun retryClearsTheErrorAndReloads() = runTest {
        val repository = FakeFlowerListRepository(ResultNet.Error(NetworkError.NoInternet()))
        val viewModel = FlowerListViewModel(GetFlowersUseCase(repository))
        repository.flowers = FakeFlowerListRepository().flowers
        viewModel.onEvent(FlowerListEvents.Retry)
        assertNull(viewModel.state.value.error)
        assertEquals(1, viewModel.state.value.flowers.size)
    }

    @Test
    fun clickingAFlowerOpensItsDetails() = runTest {
        val viewModel = FlowerListViewModel(GetFlowersUseCase(FakeFlowerListRepository()))
        viewModel.actions.test {
            viewModel.onEvent(FlowerListEvents.FlowerClicked(1))
            assertEquals(FlowerListActions.OpenDetails(1), awaitItem())
        }
    }
}
