package com.touhidapps.about.presentation

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

interface AboutContract {
    val state: StateFlow<AboutState>
    val actions: Flow<AboutActions>
    fun onEvent(event: AboutEvents)
}
