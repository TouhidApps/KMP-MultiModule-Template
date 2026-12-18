package bd.kmp.ui.picker

import androidx.compose.runtime.Composable

internal const val JPEG_QUALITY = 85
internal const val IMAGE_FILE_NAME = "image.jpg"

/** An image the user chose, already a JPEG of at most the asked size. */
class PickedImage(val fileName: String, val bytes: ByteArray)

/**
 * Opens the platform's image picker and hands back the chosen image as a JPEG
 * whose longest side is at most [maxSide] pixels. Null where the platform has
 * no picker yet (the web): hide the button that would open it.
 */
@Composable
expect fun rememberImagePicker(maxSide: Int, onPicked: (PickedImage) -> Unit): (() -> Unit)?

/** The size that fits [width] × [height] inside [maxSide], keeping the shape. */
fun scaledSize(width: Int, height: Int, maxSide: Int): Pair<Int, Int> {
    val longest = maxOf(width, height)
    if (longest <= maxSide) return width to height
    val scale = maxSide.toDouble() / longest
    return maxOf(1, (width * scale).toInt()) to maxOf(1, (height * scale).toInt())
}
