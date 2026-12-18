package bd.kmp.notice.presentation.list

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.common.localization.Strings
import bd.kmp.notice.presentation.components.NoticeCard
import bd.kmp.ui.customUI.ErrorWithRetry
import bd.kmp.ui.error.message
import bd.kmp.ui.nav.Route
import bd.kmp.ui.rememberScreenEnv

@Composable
fun NoticeListScreen(contract: NoticeListContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()
    NoticeListContent(state, env.strings, contract::onEvent) { id -> env.navigate(Route.NoticeDetails(id)) }
}

@Composable
fun NoticeListContent(
    state: NoticeListState,
    strings: Strings,
    onEvent: (NoticeListEvents) -> Unit,
    onOpen: (String) -> Unit,
) {
    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        val error = state.error
        when {
            state.isLoading && state.items.isEmpty() -> CircularProgressIndicator()
            error != null && state.items.isEmpty() -> ErrorWithRetry(
                message = strings.message(error),
                retryText = strings.tryAgain,
                onRetry = { onEvent(NoticeListEvents.Load) },
            )
            state.items.isEmpty() -> Text(strings.noticesEmpty)
            else -> LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                items(state.items, key = { it.id }) { notice ->
                    NoticeCard(notice, strings, onOpen = { onOpen(notice.id) }, onClose = null)
                }
            }
        }
    }
}
