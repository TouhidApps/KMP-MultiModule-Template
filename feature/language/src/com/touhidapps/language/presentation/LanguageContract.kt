package com.touhidapps.language.presentation

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

interface LanguageContract {
    val state: StateFlow<LanguageState>
    val actions: Flow<LanguageActions>
    fun onEvent(event: LanguageEvents)
}
