package bd.kmp.flowers.presentation

import bd.kmp.common.error.UiError
import bd.kmp.flowers.domain.usecase.GetFlowerByIdUseCase
import bd.kmp.flowers.fakes.FakeFlowerListRepository
import bd.kmp.flowers.presentation.flowerDetails.DetailsViewModel
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse

class DetailsViewModelTest : ViewModelTest() {

    @Test
    fun loadsTheFlowerForItsId() = runTest {
        val viewModel = DetailsViewModel(flowerId = 1, getFlowerById = GetFlowerByIdUseCase(FakeFlowerListRepository()))
        assertFalse(viewModel.state.value.isLoading)
        assertEquals("Rose", viewModel.state.value.flower?.name)
    }

    @Test
    fun unknownIdShowsNotFound() = runTest {
        val viewModel = DetailsViewModel(flowerId = 9, getFlowerById = GetFlowerByIdUseCase(FakeFlowerListRepository()))
        assertEquals(UiError.NotFound, viewModel.state.value.error)
    }
}
