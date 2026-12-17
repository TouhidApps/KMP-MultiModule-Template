package bd.kmp.user

import bd.kmp.user.presentation.components.scaledSize
import kotlin.test.Test
import kotlin.test.assertEquals

class PhotoSizeTest {

    @Test
    fun largePhotosShrinkToTheLongestSideAndKeepTheirShape() {
        assertEquals(1024 to 768, scaledSize(4000, 3000))
        assertEquals(576 to 1024, scaledSize(2250, 4000))
    }

    @Test
    fun smallPhotosKeepTheirSize() {
        assertEquals(800 to 600, scaledSize(800, 600))
    }
}
