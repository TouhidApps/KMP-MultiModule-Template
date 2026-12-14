package com.touhidapps.flowers.presentation.flowerList

/** One-off effects the screen performs once (navigation, snackbars). */
sealed interface FlowerListActions {
    data class OpenDetails(val flowerId: Int) : FlowerListActions
}
