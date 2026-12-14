package com.touhidapps.language.presentation

import com.touhidapps.common.base.BaseViewModel
import com.touhidapps.language.domain.usecase.GetLanguageUseCase
import com.touhidapps.language.domain.usecase.SetLanguageUseCase
import com.touhidapps.ui.LocalizationManager
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update

class LanguageViewModel(
    getLanguage: GetLanguageUseCase,
    private val setLanguage: SetLanguageUseCase,
) : BaseViewModel(), LanguageContract {

    private val _state = MutableStateFlow(LanguageState(currentLanguage = getLanguage()))
    override val state: StateFlow<LanguageState> = _state.asStateFlow()

    private val _actions = Channel<LanguageActions>(Channel.BUFFERED)
    override val actions: Flow<LanguageActions> = _actions.receiveAsFlow()

    override fun onEvent(event: LanguageEvents) {
        when (event) {
            is LanguageEvents.LanguageSelected -> {
                setLanguage(event.language)
                LocalizationManager.updateLanguage(event.language)
                _state.update { it.copy(currentLanguage = event.language) }
            }
        }
    }
}
