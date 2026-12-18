package bd.kmp.notification

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.use
import bd.kmp.common.error.UiError
import bd.kmp.common.localization.Strings
import bd.kmp.common.localization.StringsBn
import bd.kmp.common.localization.StringsEn
import bd.kmp.notification.domain.model.InboxItem
import bd.kmp.notification.domain.model.PushAction
import bd.kmp.notification.presentation.NotificationContent
import bd.kmp.notification.presentation.NotificationState
import bd.kmp.notification.presentation.badge.NotificationBellContent
import bd.kmp.ui.nav.LocalStrings
import bd.kmp.ui.theme.AppTheme
import java.io.File
import kotlin.test.Test
import kotlin.time.Instant

/**
 * Renders the notification list and the bell to docs/screenshots/notification/.
 * Runs only with SCREENSHOTS=1: `SCREENSHOTS=1 ./kotlin test -p jvm -m notification`.
 */
class NotificationScreenshotsTest {

    private val outDir = generateSequence(File(System.getProperty("user.dir")).absoluteFile) { it.parentFile }
        .first { it.resolve("project.yaml").exists() }
        .resolve("docs/screenshots/notification")

    private fun item(id: String, title: String, body: String, day: Int, read: Boolean) = InboxItem(
        id = id,
        title = title,
        body = body,
        imageUrl = null,
        action = PushAction.OpenList,
        sentAt = Instant.parse("2026-12-${day}T08:40:00Z"),
        isRead = read,
    )

    private val items = listOf(
        item("p3", "Weekend offer", "Half price on every bouquet until Sunday.", 18, read = false),
        item("p2", "Your order is on its way", "It should arrive tomorrow morning.", 16, read = false),
        item("p1", "Welcome!", "Thanks for installing the app. Tap here to see what's new.", 12, read = true),
    )

    @Test
    fun captureList() {
        if (System.getenv("SCREENSHOTS") != "1") return
        listOf(false to "light", true to "dark").forEach { (dark, mode) ->
            capture("list-$mode", dark, StringsEn) { NotificationContent(NotificationState(items = items), StringsEn) {} }
        }
        capture("empty-light", dark = false, StringsEn) { NotificationContent(NotificationState(), StringsEn) {} }
        capture("offline-light", dark = false, StringsEn) {
            NotificationContent(NotificationState(error = UiError.Offline), StringsEn) {}
        }
        capture("list-bn-light", dark = false, StringsBn) { NotificationContent(NotificationState(items = items), StringsBn) {} }
        capture("bell-light", dark = false, StringsEn, width = 600, height = 200) {
            Surface(color = MaterialTheme.colorScheme.primary) {
                Row(Modifier.padding(16.dp)) {
                    NotificationBellContent(3, "", MaterialTheme.colorScheme.onPrimary) {}
                    NotificationBellContent(120, "", MaterialTheme.colorScheme.onPrimary) {}
                    NotificationBellContent(0, "", MaterialTheme.colorScheme.onPrimary) {}
                }
            }
        }
    }

    private fun capture(
        name: String,
        dark: Boolean,
        strings: Strings,
        width: Int = WIDTH,
        height: Int = HEIGHT,
        content: @Composable () -> Unit,
    ) {
        ImageComposeScene(width = width, height = height, density = Density(DENSITY)) {
            CompositionLocalProvider(LocalStrings provides strings) {
                AppTheme(colorSchemeIndex = if (dark) DARK_SCHEME else LIGHT_SCHEME) {
                    Surface(color = MaterialTheme.colorScheme.background) { content() }
                }
            }
        }.use { scene ->
            val png = scene.render().encodeToData()?.bytes ?: return
            outDir.mkdirs()
            outDir.resolve("$name.png").writeBytes(png)
        }
    }

    private companion object {
        const val WIDTH = 1080
        const val HEIGHT = 2340
        const val DENSITY = 2.75f
        const val LIGHT_SCHEME = 0
        const val DARK_SCHEME = 1
    }
}
