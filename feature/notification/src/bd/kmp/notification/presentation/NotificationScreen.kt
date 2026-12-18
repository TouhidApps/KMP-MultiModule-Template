package bd.kmp.notification.presentation

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.common.localization.Strings
import bd.kmp.notification.domain.model.InboxItem
import bd.kmp.notification.domain.model.PushAction
import bd.kmp.notification.presentation.components.rememberPushActionPerformer
import bd.kmp.ui.customUI.ErrorWithRetry
import bd.kmp.ui.customUI.MyAsyncImage
import bd.kmp.ui.error.message
import bd.kmp.ui.rememberScreenEnv

@Composable
fun NotificationScreen(contract: NotificationContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()
    val perform = rememberPushActionPerformer()

    LaunchedEffect(contract) {
        contract.actions.collect { action ->
            when (action) {
                // Already on the list: nothing else to open.
                is NotificationActions.Perform -> if (action.action != PushAction.OpenList) perform(action.action)
            }
        }
    }
    NotificationContent(state, env.strings, contract::onEvent)
}

@Composable
fun NotificationContent(state: NotificationState, strings: Strings, onEvent: (NotificationEvents) -> Unit) {
    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(text = strings.notifications, style = MaterialTheme.typography.headlineMedium)
            if (state.hasUnread) {
                TextButton(onClick = { onEvent(NotificationEvents.MarkAllRead) }) { Text(strings.markAllRead) }
            }
        }
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            val error = state.error
            when {
                state.isLoading && state.items.isEmpty() -> CircularProgressIndicator()
                error != null -> ErrorWithRetry(
                    message = strings.message(error),
                    retryText = strings.tryAgain,
                    onRetry = { onEvent(NotificationEvents.Load) },
                )
                state.items.isEmpty() -> Text(strings.notificationsEmpty)
                else -> LazyColumn(modifier = Modifier.fillMaxSize()) {
                    items(state.items, key = { it.id }) { item ->
                        InboxRow(item) { onEvent(NotificationEvents.Open(item)) }
                        HorizontalDivider()
                    }
                }
            }
        }
    }
}

@Composable
private fun InboxRow(item: InboxItem, onClick: () -> Unit) {
    ListItem(
        headlineContent = {
            Text(
                item.title,
                fontWeight = if (item.isRead) FontWeight.Normal else FontWeight.Bold,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        },
        supportingContent = { Text(item.body, maxLines = 3, overflow = TextOverflow.Ellipsis) },
        overlineContent = item.sentAt?.let { { Text(it.toString().take(DATE_LENGTH)) } },
        leadingContent = item.imageUrl?.let { url ->
            {
                MyAsyncImage(
                    iUrl = url,
                    imgDescription = null,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.size(56.dp).clip(RoundedCornerShape(8.dp)),
                )
            }
        },
        trailingContent = if (item.isRead) {
            null
        } else {
            { Surface(color = MaterialTheme.colorScheme.primary, shape = CircleShape, modifier = Modifier.size(10.dp)) {} }
        },
        modifier = Modifier.clickable(onClick = onClick),
    )
}

/** "2026-12-16" from the ISO time. */
private const val DATE_LENGTH = 10
