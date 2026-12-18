package bd.kmp.notification.presentation.badge

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Notifications
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.Modifier
import androidx.compose.foundation.layout.offset
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.ui.nav.Route
import bd.kmp.ui.rememberScreenEnv
import org.koin.compose.viewmodel.koinViewModel

private const val MAX_SHOWN = 99
private const val BADGE_INSET = 12

/** The top bar's bell: opens the notification list and shows the unread count. */
@Composable
fun NotificationBell(tint: Color = Color.White) {
    val viewModel = koinViewModel<NotificationBadgeViewModel>()
    val unread by viewModel.unread.collectAsStateWithLifecycle()
    LifecycleResumeEffect(viewModel) {
        viewModel.refresh()
        onPauseOrDispose { }
    }
    val env = rememberScreenEnv()
    NotificationBellContent(
        unread = unread,
        description = if (unread > 0) env.strings.unreadNotifications(unread) else env.strings.notifications,
        tint = tint,
        onClick = { env.navigate(Route.Notification) },
    )
}

@Composable
fun NotificationBellContent(unread: Int, description: String, tint: Color, onClick: () -> Unit) {
    // The badge sits outside the button: IconButton clips its content to a circle.
    BadgedBox(
        badge = {
            if (unread > 0) {
                Badge(modifier = Modifier.offset(x = (-BADGE_INSET).dp, y = BADGE_INSET.dp)) {
                    Text(if (unread > MAX_SHOWN) "$MAX_SHOWN+" else unread.toString())
                }
            }
        },
    ) {
        IconButton(onClick = onClick, modifier = Modifier.semantics { contentDescription = description }) {
            Icon(Icons.Filled.Notifications, contentDescription = null, tint = tint)
        }
    }
}
