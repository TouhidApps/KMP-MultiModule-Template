package com.touhidapps.ui.customUI

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.touhidapps.ui.LocalizationManager
import com.touhidapps.ui.theme.myFontFamily

@Preview
@Composable
fun PreviewAlert() {
    Column {
        MyAlertDialog(
            title = "Alert Title",
            desc = "This is a description of the error or alert message.",
            onDismiss = {},
            onCancel = {},
            onOk = {}
        )
    }
}

/**
 * The app's one dialog. Pass `cancelText = null` for a single button, and
 * `dismissible = false` for a dialog that back press and outside taps can't
 * close (e.g. a force update).
 */
@Composable
fun MyAlertDialog(
    title: String,
    desc: String,
    okText: String = LocalizationManager.strings.okContinue,
    cancelText: String? = LocalizationManager.strings.cancel,
    dismissible: Boolean = true,
    onDismiss: () -> Unit,
    onCancel: () -> Unit = onDismiss,
    onOk: () -> Unit,
) {
    Dialog(
        onDismissRequest = { if (dismissible) onDismiss() },
        properties = DialogProperties(
            dismissOnBackPress = dismissible,
            dismissOnClickOutside = dismissible,
        ),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .wrapContentHeight()
                .background(MaterialTheme.colorScheme.surface, shape = RoundedCornerShape(12.dp))
                .padding(16.dp)
        ) {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center
            ) {
                Text(
                    text = title,
                    fontWeight = FontWeight.Bold,
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.onSurface,
                    fontFamily = myFontFamily()
                )
                Spacer(modifier = Modifier.height(8.dp))
                Text(
                    text = desc,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    fontFamily = myFontFamily()
                )
                Spacer(modifier = Modifier.height(16.dp))
                Row(
                    horizontalArrangement = Arrangement.End,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    if (cancelText != null) {
                        TextButton(onClick = onCancel) {
                            Text(cancelText, fontFamily = myFontFamily())
                        }
                        Spacer(modifier = Modifier.width(8.dp))
                    }
                    TextButton(onClick = onOk) {
                        Text(okText, fontFamily = myFontFamily())
                    }
                }
            }
        }
    }
}
