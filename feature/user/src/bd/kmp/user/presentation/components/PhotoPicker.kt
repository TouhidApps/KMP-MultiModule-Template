package bd.kmp.user.presentation.components

import androidx.compose.runtime.Composable
import bd.kmp.user.domain.model.PickedPhoto

/** The longest side of an uploaded photo: plenty for a profile picture, small to send. */
internal const val PHOTO_MAX_SIDE = 1024
internal const val PHOTO_JPEG_QUALITY = 85
internal const val PHOTO_FILE_NAME = "photo.jpg"

/**
 * Opens the platform's photo picker and hands back the chosen photo as a JPEG
 * of at most [PHOTO_MAX_SIDE] pixels. null where the platform has no picker
 * yet: the screen then hides "Change photo".
 */
@Composable
internal expect fun rememberPhotoPicker(onPicked: (PickedPhoto) -> Unit): (() -> Unit)?

/** The size that fits [width] × [height] inside [PHOTO_MAX_SIDE], keeping the shape. */
internal fun scaledSize(width: Int, height: Int): Pair<Int, Int> {
    val longest = maxOf(width, height)
    if (longest <= PHOTO_MAX_SIDE) return width to height
    val scale = PHOTO_MAX_SIDE.toDouble() / longest
    return maxOf(1, (width * scale).toInt()) to maxOf(1, (height * scale).toInt())
}
