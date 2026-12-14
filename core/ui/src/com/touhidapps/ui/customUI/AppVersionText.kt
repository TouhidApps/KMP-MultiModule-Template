package com.touhidapps.ui.customUI

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import com.touhidapps.ui.env.LocalAppEnvironment

/** "v1.1.1 (UAT)" in UAT, "v1.1.1" in PROD. Not translated: testers read it out. */
@Composable
fun AppVersionText(modifier: Modifier = Modifier) {
    Text(
        text = LocalAppEnvironment.current.versionLabel,
        style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        textAlign = TextAlign.Center,
        modifier = modifier.fillMaxWidth(),
    )
}
