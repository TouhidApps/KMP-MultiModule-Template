package com.touhidapps.flowers.presentation.flowerList

import com.touhidapps.common.error.UiError
import com.touhidapps.flowers.domain.model.FlowerModel

data class FlowerListState(
    val isLoading: Boolean = false,
    val flowers: List<FlowerModel> = emptyList(),
    /** Shown with `strings.message(error)`; null when the last load worked. */
    val error: UiError? = null,
)
