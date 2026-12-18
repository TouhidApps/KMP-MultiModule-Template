package bd.kmp.notice.presentation.details

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.common.localization.Strings
import bd.kmp.notice.domain.model.Notice
import bd.kmp.notice.presentation.components.colors
import bd.kmp.notice.presentation.components.icon
import bd.kmp.notice.presentation.components.label
import bd.kmp.ui.customUI.ErrorWithRetry
import bd.kmp.ui.customUI.MyAsyncImage
import bd.kmp.ui.error.message
import bd.kmp.ui.markdown.MarkdownText
import bd.kmp.ui.rememberScreenEnv

/** "2026-12-16" from the ISO time. */
private const val DATE_LENGTH = 10

@Composable
fun NoticeDetailsScreen(contract: NoticeDetailsContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()
    NoticeDetailsContent(state, env.strings, contract::onEvent)
}

@Composable
fun NoticeDetailsContent(state: NoticeDetailsState, strings: Strings, onEvent: (NoticeDetailsEvents) -> Unit) {
    val notice = state.notice
    val error = state.error
    when {
        notice != null -> NoticeBody(notice, strings)
        else -> Box(modifier = Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
            when {
                state.isLoading -> CircularProgressIndicator()
                error != null -> ErrorWithRetry(
                    message = strings.message(error),
                    retryText = strings.tryAgain,
                    onRetry = { onEvent(NoticeDetailsEvents.Load) },
                )
                state.ended -> Text(strings.noticeEnded)
            }
        }
    }
}

@Composable
private fun NoticeBody(notice: Notice, strings: Strings) {
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        SeverityChip(notice, strings)
        Text(notice.title, style = MaterialTheme.typography.headlineSmall)
        notice.startsAt?.let { starts ->
            Text(
                starts.toString().take(DATE_LENGTH),
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        notice.imageUrl?.let { url ->
            MyAsyncImage(
                iUrl = url,
                imgDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxWidth().heightIn(max = 240.dp).clip(MaterialTheme.shapes.large),
            )
        }
        MarkdownText(notice.bodyMd, modifier = Modifier.fillMaxWidth())
    }
}

@Composable
private fun SeverityChip(notice: Notice, strings: Strings) {
    val colors = notice.severity.colors()
    Surface(color = colors.container, contentColor = colors.content, shape = MaterialTheme.shapes.small) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Icon(notice.severity.icon, contentDescription = null, modifier = Modifier.size(18.dp))
            Text(notice.severity.label(strings), style = MaterialTheme.typography.labelLarge)
        }
    }
}
