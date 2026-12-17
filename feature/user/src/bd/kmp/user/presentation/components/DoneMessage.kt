package bd.kmp.user.presentation.components

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import bd.kmp.ui.customUI.FormColumn
import bd.kmp.ui.nav.LocalStrings

/** What a finished change shows: [message] and OK. */
@Composable
internal fun DoneMessage(message: String, onOk: () -> Unit) {
    FormColumn {
        Text(message, style = MaterialTheme.typography.bodyLarge)
        Button(onClick = onOk, modifier = Modifier.fillMaxWidth()) { Text(LocalStrings.current.ok) }
    }
}
