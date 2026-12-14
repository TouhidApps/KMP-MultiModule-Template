package com.touhidapps.home.presentation

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

interface HomeContract {
    val state: StateFlow<HomeState>
    val actions: Flow<HomeActions>
    fun onEvent(event: HomeEvents)
}
