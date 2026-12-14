package bd.kmp.more.presentation

import bd.kmp.common.base.BaseViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

class MoreViewModel : BaseViewModel(), MoreContract {
    private val _state = MutableStateFlow(MoreState())
    override val state: StateFlow<MoreState> = _state.asStateFlow()
}
