package bd.kmp.flowers.presentation.flowerDetails

import bd.kmp.common.error.UiError
import bd.kmp.flowers.domain.model.FlowerModel

data class DetailsState(
    val isLoading: Boolean = false,
    val flower: FlowerModel? = null,
    val error: UiError? = null,
)
