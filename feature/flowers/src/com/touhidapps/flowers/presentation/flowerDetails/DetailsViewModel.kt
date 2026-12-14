package com.touhidapps.flowers.presentation.flowerDetails

import androidx.lifecycle.viewModelScope
import com.touhidapps.common.base.BaseViewModel
import com.touhidapps.flowers.domain.usecase.GetFlowerByIdUseCase
import com.touhidapps.network.onError
import com.touhidapps.network.onSuccess
import com.touhidapps.network.toUiError
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** Gets only the id from navigation and loads the flower itself. */
class DetailsViewModel(
    private val flowerId: Int,
    private val getFlowerById: GetFlowerByIdUseCase,
) : BaseViewModel(), DetailsContract {

    private val _state = MutableStateFlow(DetailsState())
    override val state: StateFlow<DetailsState> = _state.asStateFlow()

    private val _actions = Channel<DetailsActions>(Channel.BUFFERED)
    override val actions: Flow<DetailsActions> = _actions.receiveAsFlow()

    init {
        loadFlower()
    }

    override fun onEvent(event: DetailsEvents) {
        when (event) {
            DetailsEvents.Retry -> loadFlower()
        }
    }

    private fun loadFlower() {
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, error = null) }
            getFlowerById(flowerId)
                .onSuccess { flower -> _state.update { it.copy(isLoading = false, flower = flower) } }
                .onError { error -> _state.update { it.copy(isLoading = false, error = error.toUiError()) } }
        }
    }
}
