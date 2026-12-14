package com.touhidapps.flowers.presentation

import com.touhidapps.common.error.UiError
import com.touhidapps.flowers.domain.usecase.GetFlowerByIdUseCase
import com.touhidapps.flowers.fakes.FakeFlowerListRepository
import com.touhidapps.flowers.presentation.flowerDetails.DetailsViewModel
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
