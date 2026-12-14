package com.touhidapps.home.presentation

/** One-off effects the screen performs once. */
sealed interface HomeActions {
    data object OpenFlowers : HomeActions
}
