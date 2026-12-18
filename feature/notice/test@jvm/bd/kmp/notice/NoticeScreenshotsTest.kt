package bd.kmp.notice

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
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
import bd.kmp.common.localization.Strings
import bd.kmp.common.localization.StringsBn
import bd.kmp.common.localization.StringsEn
import bd.kmp.notice.domain.model.Notice
import bd.kmp.notice.domain.model.NoticeSeverity
import bd.kmp.notice.presentation.components.NoticeCard
import bd.kmp.notice.presentation.details.NoticeDetailsContent
import bd.kmp.notice.presentation.details.NoticeDetailsState
import bd.kmp.notice.presentation.list.NoticeListContent
import bd.kmp.notice.presentation.list.NoticeListState
import bd.kmp.ui.nav.LocalStrings
import bd.kmp.ui.theme.AppTheme
import java.io.File
import kotlin.test.Test
import kotlin.time.Instant

/**
 * Renders notices to docs/screenshots/notice/.
 * Runs only with SCREENSHOTS=1: `SCREENSHOTS=1 ./kotlin test -p jvm -m notice`.
 */
class NoticeScreenshotsTest {

    private val outDir = generateSequence(File(System.getProperty("user.dir")).absoluteFile) { it.parentFile }
        .first { it.resolve("project.yaml").exists() }
        .resolve("docs/screenshots/notice")

    private fun notice(id: String, severity: NoticeSeverity, title: String, body: String) = Notice(
        id = id,
        severity = severity,
        dismissible = severity != NoticeSeverity.Critical,
        title = title,
        bodyMd = body,
        imageUrl = null,
        startsAt = Instant.parse("2026-12-18T04:00:00Z"),
        endsAt = null,
    )

    private val notices = listOf(
        notice("n1", NoticeSeverity.Critical, "Payments are slow right now", "We are working on it. Orders are **safe**."),
        notice("n2", NoticeSeverity.Warning, "Holiday hours", "Support is closed on **25 December**; replies resume the next day."),
        notice("n3", NoticeSeverity.Info, "New: dark mode", "Turn it on in *Settings → Theme*."),
    )

    private val details = notice(
        "n2",
        NoticeSeverity.Warning,
        "Holiday hours",
        """
        Support is closed on **25 December**. Replies resume the next day.

        ## What still works

        - Orders and payments
        - The help pages

        ## Need help now?

        Write to [support](mailto:help@example.com) or see the [status page](https://example.com/status).
        """.trimIndent(),
    )

    @Test
    fun capture() {
        if (System.getenv("SCREENSHOTS") != "1") return
        listOf(false to "light", true to "dark").forEach { (dark, mode) ->
            capture("list-$mode", dark, StringsEn) { NoticeListContent(NoticeListState(items = notices), StringsEn, {}, {}) }
            capture("details-$mode", dark, StringsEn) { NoticeDetailsContent(NoticeDetailsState(notice = details), StringsEn) {} }
            capture("home-cards-$mode", dark, StringsEn, height = 900) { Cards(StringsEn) }
        }
        capture("ended-light", dark = false, StringsEn) { NoticeDetailsContent(NoticeDetailsState(ended = true), StringsEn) {} }
        capture("empty-light", dark = false, StringsEn) { NoticeListContent(NoticeListState(), StringsEn, {}, {}) }
        capture("ended-bn-light", dark = false, StringsBn) { NoticeDetailsContent(NoticeDetailsState(ended = true), StringsBn) {} }
        capture("empty-bn-light", dark = false, StringsBn) { NoticeListContent(NoticeListState(), StringsBn, {}, {}) }
    }

    @Composable
    private fun Cards(strings: Strings) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            notices.forEach { NoticeCard(it, strings, onOpen = {}, onClose = if (it.dismissible) ({}) else null) }
        }
    }

    private fun capture(
        name: String,
        dark: Boolean,
        strings: Strings,
        height: Int = HEIGHT,
        content: @Composable () -> Unit,
    ) {
        ImageComposeScene(width = WIDTH, height = height, density = Density(DENSITY)) {
            CompositionLocalProvider(LocalStrings provides strings) {
                AppTheme(colorSchemeIndex = if (dark) 1 else 0) {
                    Surface(color = MaterialTheme.colorScheme.background, modifier = Modifier.fillMaxSize()) { content() }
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
    }
}
