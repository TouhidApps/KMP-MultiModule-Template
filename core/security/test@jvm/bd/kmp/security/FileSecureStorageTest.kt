package bd.kmp.security

import kotlinx.coroutines.test.runTest
import java.nio.file.Files
import java.nio.file.attribute.PosixFilePermission
import kotlin.io.path.exists
import kotlin.io.path.readText
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class FileSecureStorageTest {

    private val directory = Files.createTempDirectory("secure-store-test")

    @Test
    fun valuesSurviveANewInstance() = runTest {
        FileSecureStorage(directory).put("auth.access", "a=b:c\nd")

        assertEquals("a=b:c\nd", FileSecureStorage(directory).get("auth.access"))
    }

    @Test
    fun onlyTheUserCanReadTheFile() = runTest {
        FileSecureStorage(directory).put("k", "v")

        val file = directory.resolve(FileSecureStorage.FILE_NAME)
        if (file.fileSystem.supportedFileAttributeViews().contains("posix")) {
            assertEquals(
                setOf(PosixFilePermission.OWNER_READ, PosixFilePermission.OWNER_WRITE),
                Files.getPosixFilePermissions(file),
            )
        }
        assertTrue(file.readText().isNotEmpty())
    }

    @Test
    fun removeAndClearForgetValues() = runTest {
        val storage = FileSecureStorage(directory)
        storage.put("a", "1")
        storage.put("b", "2")

        storage.remove("a")
        assertNull(FileSecureStorage(directory).get("a"))
        assertEquals("2", storage.get("b"))

        storage.clear()
        assertNull(FileSecureStorage(directory).get("b"))
        assertFalse(directory.resolve(FileSecureStorage.FILE_NAME).exists())
    }

    @Test
    fun aMissingFileMeansNothingStored() = runTest {
        assertNull(FileSecureStorage(directory.resolve("new")).get("a"))
    }
}
