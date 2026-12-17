package bd.kmp.user.presentation.components

import androidx.compose.runtime.Composable
import bd.kmp.user.domain.model.PickedPhoto

/** Not on the web yet: "Change photo" is hidden there (docs/features/app-profile.md). */
@Composable
internal actual fun rememberPhotoPicker(onPicked: (PickedPhoto) -> Unit): (() -> Unit)? = null
