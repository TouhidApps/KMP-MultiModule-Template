package com.touhidapps.home.presentation

import androidx.lifecycle.viewModelScope
import com.touhidapps.common.base.BaseViewModel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.launch

class HomeViewModel : BaseViewModel(), HomeContract {

    private val _state = MutableStateFlow(HomeState())
    override val state: StateFlow<HomeState> = _state.asStateFlow()

    // A Channel delivers each action exactly once, even across rotation.
    private val _actions = Channel<HomeActions>(Channel.BUFFERED)
    override val actions: Flow<HomeActions> = _actions.receiveAsFlow()

    override fun onEvent(event: HomeEvents) {
        when (event) {
            HomeEvents.OpenFlowersClicked -> viewModelScope.launch { _actions.send(HomeActions.OpenFlowers) }
        }
    }
}
