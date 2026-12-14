package com.touhidapps.flowers.presentation.flowerList

import androidx.lifecycle.viewModelScope
import com.touhidapps.common.base.BaseViewModel
import com.touhidapps.flowers.domain.usecase.GetFlowersUseCase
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

class FlowerListViewModel(
    private val getFlowers: GetFlowersUseCase,
) : BaseViewModel(), FlowerListContract {

    private val _state = MutableStateFlow(FlowerListState())
    override val state: StateFlow<FlowerListState> = _state.asStateFlow()

    // A Channel delivers each action exactly once, even if the screen
    // is not collecting at the moment it is sent (e.g. during rotation).
    private val _actions = Channel<FlowerListActions>(Channel.BUFFERED)
    override val actions: Flow<FlowerListActions> = _actions.receiveAsFlow()

    init {
        loadFlowers()
    }

    override fun onEvent(event: FlowerListEvents) {
        when (event) {
            FlowerListEvents.Retry -> loadFlowers()
            is FlowerListEvents.FlowerClicked -> viewModelScope.launch {
                _actions.send(FlowerListActions.OpenDetails(event.id))
            }
        }
    }

    private fun loadFlowers() {
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, error = null) }
            getFlowers()
                .onSuccess { data ->
                    _state.update { it.copy(isLoading = false, flowers = data.flowers) }
                }
                .onError { error ->
                    _state.update { it.copy(isLoading = false, flowers = emptyList(), error = error.toUiError()) }
                }
        }
    }
}
