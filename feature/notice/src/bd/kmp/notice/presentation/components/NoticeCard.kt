package bd.kmp.notice.presentation.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import bd.kmp.common.localization.Strings
import bd.kmp.notice.domain.model.Notice
import bd.kmp.ui.markdown.Markdown

private const val PREVIEW_LINES = 3

/** A notice as a card: icon, title and the start of its text. [onClose] null: no close button. */
@Composable
fun NoticeCard(
    notice: Notice,
    strings: Strings,
    onOpen: () -> Unit,
    onClose: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val colors = notice.severity.colors()
    val preview = remember(notice.bodyMd) { Markdown.plainText(notice.bodyMd) }
    Card(
        colors = CardDefaults.cardColors(containerColor = colors.container, contentColor = colors.content),
        modifier = modifier.fillMaxWidth().clickable(onClick = onOpen),
    ) {
        Row(modifier = Modifier.padding(start = 16.dp, top = 12.dp, bottom = 12.dp, end = 4.dp)) {
            Icon(
                notice.severity.icon,
                contentDescription = notice.severity.label(strings),
                modifier = Modifier.padding(top = 2.dp),
            )
            Spacer(Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                Text(notice.title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                if (preview.isNotEmpty()) {
                    Text(
                        preview,
                        style = MaterialTheme.typography.bodyMedium,
                        maxLines = PREVIEW_LINES,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            if (onClose != null) {
                IconButton(onClick = onClose, modifier = Modifier.align(Alignment.Top)) {
                    Icon(Icons.Filled.Close, contentDescription = strings.closeNotice)
                }
            }
        }
    }
}
