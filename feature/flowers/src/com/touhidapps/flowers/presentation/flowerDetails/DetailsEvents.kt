package com.touhidapps.flowers.presentation.flowerDetails

sealed interface DetailsEvents {
    data object Retry : DetailsEvents
}
