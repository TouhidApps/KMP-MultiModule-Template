package bd.kmp.notice.presentation.components

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Error
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import bd.kmp.common.localization.Strings
import bd.kmp.notice.domain.model.NoticeSeverity

/** Container and content colours for a notice, from the theme. */
internal data class NoticeColors(val container: Color, val content: Color)

@Composable
internal fun NoticeSeverity.colors(): NoticeColors {
    val scheme = MaterialTheme.colorScheme
    return when (this) {
        NoticeSeverity.Critical -> NoticeColors(scheme.errorContainer, scheme.onErrorContainer)
        NoticeSeverity.Warning -> NoticeColors(scheme.tertiaryContainer, scheme.onTertiaryContainer)
        NoticeSeverity.Info -> NoticeColors(scheme.secondaryContainer, scheme.onSecondaryContainer)
    }
}

internal val NoticeSeverity.icon: ImageVector
    get() = when (this) {
        NoticeSeverity.Critical -> Icons.Filled.Error
        NoticeSeverity.Warning -> Icons.Filled.Warning
        NoticeSeverity.Info -> Icons.Filled.Info
    }

internal fun NoticeSeverity.label(strings: Strings): String = when (this) {
    NoticeSeverity.Critical -> strings.noticeCritical
    NoticeSeverity.Warning -> strings.noticeWarning
    NoticeSeverity.Info -> strings.noticeInfo
}
