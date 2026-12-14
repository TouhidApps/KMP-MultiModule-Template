package bd.kmp.home.presentation

/** One-off effects the screen performs once. */
sealed interface HomeActions {
    data object OpenFlowers : HomeActions
}
