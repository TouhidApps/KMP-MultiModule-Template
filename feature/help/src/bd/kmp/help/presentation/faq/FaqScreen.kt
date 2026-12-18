package bd.kmp.help.presentation.faq

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.ExpandLess
import androidx.compose.material.icons.filled.ExpandMore
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.common.localization.Strings
import bd.kmp.help.domain.model.Faq
import bd.kmp.ui.customUI.ErrorWithRetry
import bd.kmp.ui.error.message
import bd.kmp.ui.markdown.MarkdownText
import bd.kmp.ui.nav.Route
import bd.kmp.ui.rememberScreenEnv

@Composable
fun FaqScreen(contract: FaqContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()
    FaqContent(state, env.strings, contract::onEvent) { env.navigate(Route.Feedback) }
}

/** The questions, with "Send feedback" above them so it is there even when they fail to load. */
@Composable
fun FaqContent(state: FaqState, strings: Strings, onEvent: (FaqEvents) -> Unit, onSendFeedback: () -> Unit) {
    Column(modifier = Modifier.fillMaxSize()) {
        FilledTonalButton(onClick = onSendFeedback, modifier = Modifier.fillMaxWidth().padding(16.dp)) {
            Icon(Icons.AutoMirrored.Filled.Send, contentDescription = null, modifier = Modifier.padding(end = 8.dp))
            Text(strings.sendFeedback)
        }
        Text(
            strings.faqs,
            style = MaterialTheme.typography.titleLarge,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
        )
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            val error = state.error
            when {
                state.isLoading && state.faqs.isEmpty() -> CircularProgressIndicator()
                error != null && state.faqs.isEmpty() -> ErrorWithRetry(
                    message = strings.message(error),
                    retryText = strings.tryAgain,
                    onRetry = { onEvent(FaqEvents.Load) },
                )
                state.faqs.isEmpty() -> Text(strings.faqsEmpty)
                else -> LazyColumn(modifier = Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 16.dp)) {
                    items(state.faqs, key = { it.id }) { faq ->
                        FaqRow(faq, open = faq.id == state.openId) { onEvent(FaqEvents.Toggle(faq.id)) }
                        HorizontalDivider()
                    }
                }
            }
        }
    }
}

@Composable
private fun FaqRow(faq: Faq, open: Boolean, onToggle: () -> Unit) {
    Column {
        ListItem(
            headlineContent = { Text(faq.question, style = MaterialTheme.typography.titleMedium) },
            trailingContent = {
                Icon(if (open) Icons.Filled.ExpandLess else Icons.Filled.ExpandMore, contentDescription = null)
            },
            modifier = Modifier.clickable(onClick = onToggle),
        )
        if (open) {
            MarkdownText(faq.answerMd, modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 16.dp))
        }
    }
}
