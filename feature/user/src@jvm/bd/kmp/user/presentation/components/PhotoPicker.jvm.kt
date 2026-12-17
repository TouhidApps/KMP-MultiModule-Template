package bd.kmp.user.presentation.components

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import bd.kmp.user.domain.model.PickedPhoto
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

private val PHOTO_EXTENSIONS = setOf("png", "jpg", "jpeg", "webp", "gif", "bmp")

/** The desktop's own file dialog. */
@Composable
internal actual fun rememberPhotoPicker(onPicked: (PickedPhoto) -> Unit): (() -> Unit)? {
    val scope = rememberCoroutineScope()
    val latestOnPicked by rememberUpdatedState(onPicked)
    return remember(scope) {
        {
            val dialog = FileDialog(null as Frame?, null, FileDialog.LOAD).apply {
                setFilenameFilter { _, name -> name.substringAfterLast('.').lowercase() in PHOTO_EXTENSIONS }
                isVisible = true
            }
            val file = dialog.file?.let { File(dialog.directory, it) }
            if (file != null) {
                scope.launch { withContext(Dispatchers.IO) { readPhoto(file) }?.let(latestOnPicked) }
            }
        }
    }
}

private fun readPhoto(file: File): PickedPhoto? {
    val source = ImageIO.read(file) ?: return null
    val (width, height) = scaledSize(source.width, source.height)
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
            compressionQuality = PHOTO_JPEG_QUALITY / 100f
        }
        writer.write(null, IIOImage(scaled, null, null), params)
        writer.dispose()
    }
    return PickedPhoto(PHOTO_FILE_NAME, out.toByteArray())
}
