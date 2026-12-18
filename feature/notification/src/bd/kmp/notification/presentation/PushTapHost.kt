package bd.kmp.notification.presentation

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import bd.kmp.notification.domain.PushTapHandler
import bd.kmp.notification.presentation.components.rememberPushActionPerformer
import org.koin.compose.koinInject

/**
 * Opens what a push tapped in the tray points at. Place it inside
 * MainNavigation (its overlay), so it can navigate.
 */
@Composable
fun PushTapHost() {
    val handler: PushTapHandler = koinInject()
    val perform = rememberPushActionPerformer()
    LaunchedEffect(handler) {
        handler.actions.collect { perform(it) }
    }
}
