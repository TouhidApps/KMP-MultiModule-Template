package bd.kmp.ui.picker

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.awt.FileDialog
import java.awt.Frame
import java.awt.RenderingHints
import java.awt.image.BufferedImage
import java.io.ByteArrayOutputStream
import java.io.File
import javax.imageio.IIOImage
import javax.imageio.ImageIO
import javax.imageio.ImageWriteParam

private val IMAGE_EXTENSIONS = setOf("png", "jpg", "jpeg", "webp", "gif", "bmp")

/** The desktop's own file dialog. */
@Composable
actual fun rememberImagePicker(maxSide: Int, onPicked: (PickedImage) -> Unit): (() -> Unit)? {
    val scope = rememberCoroutineScope()
    val latestOnPicked by rememberUpdatedState(onPicked)
    return remember(scope, maxSide) {
        {
            val dialog = FileDialog(null as Frame?, null, FileDialog.LOAD).apply {
                setFilenameFilter { _, name -> name.substringAfterLast('.').lowercase() in IMAGE_EXTENSIONS }
                isVisible = true
            }
            val file = dialog.file?.let { File(dialog.directory, it) }
            if (file != null) {
                scope.launch { withContext(Dispatchers.IO) { readImage(file, maxSide) }?.let(latestOnPicked) }
            }
        }
    }
}

private fun readImage(file: File, maxSide: Int): PickedImage? {
    val source = ImageIO.read(file) ?: return null
    val (width, height) = scaledSize(source.width, source.height, maxSide)
    val scaled = BufferedImage(width, height, BufferedImage.TYPE_INT_RGB)
    scaled.createGraphics().apply {
        setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR)
        drawImage(source, 0, 0, width, height, java.awt.Color.WHITE, null)
        dispose()
    }
    val out = ByteArrayOutputStream()
    val writer = ImageIO.getImageWritersByFormatName("jpg").next()
    ImageIO.createImageOutputStream(out).use { stream ->
        writer.output = stream
        val params = writer.defaultWriteParam.apply {
            compressionMode = ImageWriteParam.MODE_EXPLICIT
            compressionQuality = JPEG_QUALITY / 100f
        }
        writer.write(null, IIOImage(scaled, null, null), params)
        writer.dispose()
    }
    return PickedImage(IMAGE_FILE_NAME, out.toByteArray())
}
