package bd.kmp.help.presentation.feedback

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AddPhotoAlternate
import androidx.compose.material.icons.filled.Image
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.common.localization.Strings
import bd.kmp.help.domain.model.FeedbackCategory
import bd.kmp.help.domain.model.FeedbackField
import bd.kmp.help.domain.model.Screenshot
import bd.kmp.ui.customUI.FormColumn
import bd.kmp.ui.customUI.FormErrorText
import bd.kmp.ui.customUI.FormTextField
import bd.kmp.ui.error.message
import bd.kmp.ui.nav.Route
import bd.kmp.ui.picker.rememberImagePicker
import bd.kmp.ui.rememberScreenEnv

/** Big enough to read the text on a phone screenshot, small enough to send quickly. */
private const val SCREENSHOT_MAX_SIDE = 2048
private const val MESSAGE_MIN_LINES = 5
private const val BYTES_PER_KB = 1024

@Composable
fun FeedbackScreen(contract: FeedbackContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()
    val pickScreenshot = rememberImagePicker(SCREENSHOT_MAX_SIDE) { image ->
        contract.onEvent(FeedbackEvents.ScreenshotPicked(Screenshot(image.fileName, image.bytes)))
    }
    FeedbackContent(state, env.strings, contract::onEvent, pickScreenshot) { env.navigate(Route.Back) }
}

/** [onPickScreenshot] null: this platform has no picker, so there is no screenshot button. */
@Composable
fun FeedbackContent(
    state: FeedbackState,
    strings: Strings,
    onEvent: (FeedbackEvents) -> Unit,
    onPickScreenshot: (() -> Unit)?,
    onDone: () -> Unit,
) {
    FormColumn {
        if (state.sent) {
            Text(strings.feedbackSent, style = MaterialTheme.typography.titleMedium)
            TextButton(onClick = onDone) { Text(strings.help) }
            return@FormColumn
        }
        Topics(state, strings, onEvent)
        OutlinedTextField(
            value = state.message,
            onValueChange = { onEvent(FeedbackEvents.MessageChanged(it)) },
            label = { Text(strings.feedbackMessage) },
            minLines = MESSAGE_MIN_LINES,
            isError = state.fieldError == FeedbackField.Message,
            supportingText = if (state.fieldError == FeedbackField.Message) ({ Text(strings.errorFeedbackMessage) }) else null,
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
            modifier = Modifier.fillMaxWidth(),
        )
        if (state.askEmail) {
            FormTextField(
                value = state.email,
                onValueChange = { onEvent(FeedbackEvents.EmailChanged(it)) },
                label = strings.feedbackReplyEmail,
                keyboardType = KeyboardType.Email,
                error = if (state.fieldError == FeedbackField.Email) strings.errorFeedbackEmail else null,
                onDone = {},
            )
            if (state.fieldError != FeedbackField.Email) {
                Text(strings.feedbackReplyEmailHint, style = MaterialTheme.typography.bodySmall)
            }
        }
        if (onPickScreenshot != null) ScreenshotRow(state.screenshot, strings, onPickScreenshot, onEvent)
        if (state.fieldError == FeedbackField.Screenshot) FormErrorText(strings.errorScreenshotField)
        FormErrorText(
            when {
                state.tooMany -> strings.errorTooManyTries
                else -> state.error?.let { strings.message(it) }
            },
        )
        Button(
            onClick = { onEvent(FeedbackEvents.Send) },
            enabled = !state.isSending,
            modifier = Modifier.fillMaxWidth(),
        ) {
            if (state.isSending) CircularProgressIndicator(modifier = Modifier.size(20.dp), strokeWidth = 2.dp)
            else Text(strings.feedbackSend)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Topics(state: FeedbackState, strings: Strings, onEvent: (FeedbackEvents) -> Unit) {
    Text(strings.feedbackTopic, style = MaterialTheme.typography.titleSmall)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FeedbackCategory.entries.forEach { category ->
            FilterChip(
                selected = state.category == category,
                onClick = { onEvent(FeedbackEvents.CategoryChosen(category)) },
                label = { Text(category.label(strings)) },
            )
        }
    }
    if (state.fieldError == FeedbackField.Category) FormErrorText(strings.errorFeedbackTopic)
}

@Composable
private fun ScreenshotRow(
    screenshot: Screenshot?,
    strings: Strings,
    onPick: () -> Unit,
    onEvent: (FeedbackEvents) -> Unit,
) {
    if (screenshot == null) {
        OutlinedButton(onClick = onPick, modifier = Modifier.fillMaxWidth()) {
            Icon(Icons.Filled.AddPhotoAlternate, contentDescription = null)
            Text(strings.addScreenshot, modifier = Modifier.padding(start = 8.dp))
        }
        return
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Icon(Icons.Filled.Image, contentDescription = null)
        Text(
            strings.screenshotAdded(maxOf(1, screenshot.bytes.size / BYTES_PER_KB)),
            modifier = Modifier.weight(1f),
        )
        TextButton(onClick = { onEvent(FeedbackEvents.RemoveScreenshot) }) { Text(strings.removeScreenshot) }
    }
}

private fun FeedbackCategory.label(strings: Strings): String = when (this) {
    FeedbackCategory.Bug -> strings.feedbackBug
    FeedbackCategory.Feature -> strings.feedbackFeature
    FeedbackCategory.Question -> strings.feedbackQuestion
    FeedbackCategory.Complaint -> strings.feedbackComplaint
    FeedbackCategory.Praise -> strings.feedbackPraise
    FeedbackCategory.Other -> strings.feedbackOther
}
