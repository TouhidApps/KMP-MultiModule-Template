package bd.kmp.ui.picker

import androidx.compose.runtime.Composable

/** Not on the web yet: buttons that pick an image are hidden there. */
@Composable
actual fun rememberImagePicker(maxSide: Int, onPicked: (PickedImage) -> Unit): (() -> Unit)? = null
