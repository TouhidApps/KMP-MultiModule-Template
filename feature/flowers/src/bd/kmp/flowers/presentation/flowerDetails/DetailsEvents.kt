package bd.kmp.flowers.presentation.flowerDetails

sealed interface DetailsEvents {
    data object Retry : DetailsEvents
}
