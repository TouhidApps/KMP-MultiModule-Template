package bd.kmp.ui.dialog

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.WarningAmber
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties
import bd.kmp.ui.LocalizationManager

/** [Danger]: the confirm button is red and a warning icon shows. Use it for deleting or anything that can't be undone. */
enum class DialogTone { Normal, Danger }

/** One option of a [ChoiceDialog]. */
data class DialogChoice<T>(val value: T, val label: String)

/**
 * Asks before an action. [dismissText] null: one button only.
 * [dismissible] false: back and taps outside don't close it (a force update).
 */
@Composable
fun ConfirmDialog(
    title: String,
    message: String,
    confirmText: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
    dismissText: String? = LocalizationManager.strings.cancel,
    tone: DialogTone = DialogTone.Normal,
    dismissible: Boolean = true,
) {
    AlertDialog(
        onDismissRequest = { if (dismissible) onDismiss() },
        properties = DialogProperties(dismissOnBackPress = dismissible, dismissOnClickOutside = dismissible),
        icon = if (tone == DialogTone.Danger) ({ WarningIcon() }) else null,
        title = { Text(title) },
        text = { Text(message) },
        confirmButton = { ConfirmButton(confirmText, tone, onConfirm) },
        dismissButton = dismissText?.let { text -> { TextButton(onClick = onDismiss) { Text(text) } } },
    )
}

/** Tells something; one button closes it. */
@Composable
fun InfoDialog(
    title: String,
    message: String,
    onDismiss: () -> Unit,
    buttonText: String = LocalizationManager.strings.ok,
    dismissible: Boolean = true,
) {
    ConfirmDialog(
        title = title,
        message = message,
        confirmText = buttonText,
        onConfirm = onDismiss,
        onDismiss = onDismiss,
        dismissText = null,
        dismissible = dismissible,
    )
}

/**
 * Picks one of [choices]. Starts on [selected]; [onChoose] gets the pick only
 * when confirmed, so cancelling keeps the current value.
 */
@Composable
fun <T> ChoiceDialog(
    title: String,
    choices: List<DialogChoice<T>>,
    selected: T?,
    onChoose: (T) -> Unit,
    onDismiss: () -> Unit,
    confirmText: String = LocalizationManager.strings.ok,
    dismissText: String = LocalizationManager.strings.cancel,
) {
    var picked by remember(selected) { mutableStateOf(selected) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { ChoiceList(choices, picked) { picked = it } },
        confirmButton = {
            val choice = picked
            TextButton(onClick = { if (choice != null) onChoose(choice) }, enabled = choice != null) {
                Text(confirmText)
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(dismissText) } },
    )
}

@Composable
private fun <T> ChoiceList(choices: List<DialogChoice<T>>, picked: T?, onPick: (T) -> Unit) {
    Column(
        modifier = Modifier
            .heightIn(max = CHOICE_LIST_MAX_HEIGHT.dp)
            .verticalScroll(rememberScrollState())
            .selectableGroup(),
    ) {
        choices.forEach { choice ->
            val isPicked = choice.value == picked
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .selectable(selected = isPicked, role = Role.RadioButton) { onPick(choice.value) },
            ) {
                RadioButton(selected = isPicked, onClick = null)
                Text(choice.label, modifier = Modifier.padding(start = 12.dp))
            }
        }
    }
}

@Composable
private fun ConfirmButton(text: String, tone: DialogTone, onClick: () -> Unit) {
    when (tone) {
        DialogTone.Normal -> TextButton(onClick = onClick) { Text(text) }
        DialogTone.Danger -> Button(
            onClick = onClick,
            colors = ButtonDefaults.buttonColors(
                containerColor = MaterialTheme.colorScheme.error,
                contentColor = MaterialTheme.colorScheme.onError,
            ),
        ) { Text(text) }
    }
}

@Composable
private fun WarningIcon() {
    Icon(
        Icons.Filled.WarningAmber,
        contentDescription = LocalizationManager.strings.warning,
        tint = MaterialTheme.colorScheme.error,
    )
}

private const val CHOICE_LIST_MAX_HEIGHT = 360
