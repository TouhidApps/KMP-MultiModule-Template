package bd.kmp.help

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import bd.kmp.help.presentation.faq.FaqContract
import bd.kmp.help.presentation.faq.FaqScreen
import bd.kmp.help.presentation.faq.FaqViewModel
import bd.kmp.help.presentation.feedback.FeedbackContract
import bd.kmp.help.presentation.feedback.FeedbackScreen
import bd.kmp.help.presentation.feedback.FeedbackViewModel
import bd.kmp.ui.nav.Route
import bd.kmp.ui.nav.TwoPaneScene
import org.koin.compose.viewmodel.koinViewModel

fun EntryProviderScope<NavKey>.helpEntry() {
    entry<Route.Help>(metadata = TwoPaneScene.twoPane()) {
        val contract: FaqContract = koinViewModel<FaqViewModel>()
        FaqScreen(contract)
    }
    entry<Route.Feedback>(metadata = TwoPaneScene.twoPane()) {
        val contract: FeedbackContract = koinViewModel<FeedbackViewModel>()
        FeedbackScreen(contract)
    }
}
