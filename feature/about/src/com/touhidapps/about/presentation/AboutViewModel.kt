package com.touhidapps.about.presentation

import com.touhidapps.common.base.BaseViewModel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow

class AboutViewModel : BaseViewModel(), AboutContract {

    private val _state = MutableStateFlow(AboutState())
    override val state: StateFlow<AboutState> = _state.asStateFlow()

    private val _actions = Channel<AboutActions>(Channel.BUFFERED)
    override val actions: Flow<AboutActions> = _actions.receiveAsFlow()

    override fun onEvent(event: AboutEvents) = Unit
}
