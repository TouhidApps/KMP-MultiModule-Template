package com.touhidapps.flowers.presentation.flowerDetails

import com.touhidapps.common.error.UiError
import com.touhidapps.flowers.domain.model.FlowerModel

data class DetailsState(
    val isLoading: Boolean = false,
    val flower: FlowerModel? = null,
    val error: UiError? = null,
)
