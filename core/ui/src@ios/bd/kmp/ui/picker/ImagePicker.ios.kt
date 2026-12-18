package bd.kmp.ui.picker

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.addressOf
import kotlinx.cinterop.useContents
import kotlinx.cinterop.usePinned
import platform.CoreGraphics.CGRectMake
import platform.CoreGraphics.CGSizeMake
import platform.Foundation.NSData
import platform.PhotosUI.PHPickerConfiguration
import platform.PhotosUI.PHPickerFilter
import platform.PhotosUI.PHPickerResult
import platform.PhotosUI.PHPickerViewController
import platform.PhotosUI.PHPickerViewControllerDelegateProtocol
import platform.UIKit.UIApplication
import platform.UIKit.UIGraphicsImageRenderer
import platform.UIKit.UIGraphicsImageRendererFormat
import platform.UIKit.UIImage
import platform.UIKit.UIImageJPEGRepresentation
import platform.UIKit.UIViewController
import platform.darwin.NSObject
import platform.darwin.dispatch_async
import platform.darwin.dispatch_get_main_queue
import platform.posix.memcpy

private const val IMAGE_TYPE = "public.image"

/** PHPicker: no photo library permission needed. */
@Composable
actual fun rememberImagePicker(maxSide: Int, onPicked: (PickedImage) -> Unit): (() -> Unit)? {
    val latestOnPicked by rememberUpdatedState(onPicked)
    // Held here: the picker keeps only a weak reference to its delegate.
    val delegate = remember(maxSide) { PickerDelegate(maxSide) { latestOnPicked(it) } }
    return remember(delegate) {
        {
            val configuration = PHPickerConfiguration().apply {
                filter = PHPickerFilter.imagesFilter
                selectionLimit = 1
            }
            val picker = PHPickerViewController(configuration = configuration)
            picker.delegate = delegate
            topViewController()?.presentViewController(picker, animated = true, completion = null)
        }
    }
}

private class PickerDelegate(
    private val maxSide: Int,
    private val onPicked: (PickedImage) -> Unit,
) :
    NSObject(), PHPickerViewControllerDelegateProtocol {

    override fun picker(picker: PHPickerViewController, didFinishPicking: List<*>) {
        picker.dismissViewControllerAnimated(true, completion = null)
        val result = didFinishPicking.firstOrNull() as? PHPickerResult ?: return
        result.itemProvider.loadDataRepresentationForTypeIdentifier(IMAGE_TYPE) { data, _ ->
            val image = data?.let { toJpeg(it, maxSide) } ?: return@loadDataRepresentationForTypeIdentifier
            dispatch_async(dispatch_get_main_queue()) { onPicked(image) }
        }
    }
}

/** Any image the system can read (HEIC included), drawn upright and saved as JPEG. */
@OptIn(ExperimentalForeignApi::class)
private fun toJpeg(data: NSData, maxSide: Int): PickedImage? {
    val image = UIImage(data = data)
    val (width, height) = image.size.useContents { scaledSize(width.toInt(), height.toInt(), maxSide) }
    if (width <= 0 || height <= 0) return null
    // Scale 1: one pixel per point, not the screen's 2x or 3x.
    val format = UIGraphicsImageRendererFormat.defaultFormat().apply { scale = 1.0 }
    val renderer = UIGraphicsImageRenderer(size = CGSizeMake(width.toDouble(), height.toDouble()), format = format)
    val scaled = renderer.imageWithActions { _ ->
        image.drawInRect(CGRectMake(0.0, 0.0, width.toDouble(), height.toDouble()))
    }
    val jpeg = UIImageJPEGRepresentation(scaled, JPEG_QUALITY / 100.0) ?: return null
    val bytes = ByteArray(jpeg.length.toInt())
    if (bytes.isEmpty()) return null
    bytes.usePinned { memcpy(it.addressOf(0), jpeg.bytes, jpeg.length) }
    return PickedImage(IMAGE_FILE_NAME, bytes)
}

private fun topViewController(): UIViewController? {
    var top = UIApplication.sharedApplication.keyWindow?.rootViewController
    while (top?.presentedViewController != null) top = top.presentedViewController
    return top
}
