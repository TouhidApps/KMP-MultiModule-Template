package bd.kmp.flowers.presentation.flowerList

import bd.kmp.common.error.UiError
import bd.kmp.flowers.domain.model.FlowerModel

data class FlowerListState(
    val isLoading: Boolean = false,
    val flowers: List<FlowerModel> = emptyList(),
    /** Shown with `strings.message(error)`; null when the last load worked. */
    val error: UiError? = null,
)
