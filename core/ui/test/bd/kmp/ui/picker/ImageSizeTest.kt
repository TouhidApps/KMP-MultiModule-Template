package bd.kmp.ui.picker

import kotlin.test.Test
import kotlin.test.assertEquals

class ImageSizeTest {

    @Test
    fun largeImagesShrinkToTheLongestSideAndKeepTheirShape() {
        assertEquals(1024 to 768, scaledSize(4000, 3000, maxSide = 1024))
        assertEquals(576 to 1024, scaledSize(2250, 4000, maxSide = 1024))
        assertEquals(2048 to 1536, scaledSize(4000, 3000, maxSide = 2048))
    }

    @Test
    fun smallImagesKeepTheirSize() {
        assertEquals(800 to 600, scaledSize(800, 600, maxSide = 1024))
    }

    @Test
    fun aVeryThinImageKeepsAtLeastOnePixel() {
        assertEquals(1024 to 1, scaledSize(10_000, 2, maxSide = 1024))
    }
}
