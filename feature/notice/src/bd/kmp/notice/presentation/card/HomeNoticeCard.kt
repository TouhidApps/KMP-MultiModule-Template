package bd.kmp.notice.presentation.card

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.notice.presentation.components.NoticeCard
import bd.kmp.ui.nav.Route
import bd.kmp.ui.rememberScreenEnv
import org.koin.compose.viewmodel.koinViewModel

/** The most important notice not closed yet, for the home screen. Nothing when there is none. */
@Composable
fun HomeNoticeCard(modifier: Modifier = Modifier) {
    val contract: NoticeCardContract = koinViewModel<NoticeCardViewModel>()
    val state by contract.state.collectAsStateWithLifecycle()
    // The view model loads on start; later resumes (the app coming back) load again.
    val firstResume = remember { mutableStateOf(true) }
    LifecycleResumeEffect(contract) {
        if (firstResume.value) firstResume.value = false else contract.onEvent(NoticeCardEvents.Refresh)
        onPauseOrDispose { }
    }
    val notice = state.notice ?: return
    val env = rememberScreenEnv()
    NoticeCard(
        notice = notice,
        strings = env.strings,
        onOpen = { env.navigate(Route.NoticeDetails(notice.id)) },
        onClose = if (notice.dismissible) ({ contract.onEvent(NoticeCardEvents.Close) }) else null,
        modifier = modifier.padding(horizontal = 16.dp, vertical = 8.dp),
    )
}
