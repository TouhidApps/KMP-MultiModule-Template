package com.touhidapps.flowers.presentation.flowerList

sealed interface FlowerListEvents {
    data object Retry : FlowerListEvents
    data class FlowerClicked(val id: Int) : FlowerListEvents
}
