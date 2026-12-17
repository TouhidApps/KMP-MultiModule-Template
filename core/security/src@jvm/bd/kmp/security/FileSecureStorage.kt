package bd.kmp.security

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption
import java.nio.file.attribute.PosixFilePermissions
import java.util.Properties
import kotlin.io.path.deleteIfExists
import kotlin.io.path.exists
import kotlin.io.path.inputStream
import kotlin.io.path.outputStream

/**
 * Desktop: values in `directory/secure-store.properties`, readable and
 * writable by the user only (`rw-------`, the folder `rwx------`) where the
 * file system has POSIX permissions. Without an OS keychain library this is
 * as safe as the user's account; anyone signed in as the user can read it.
 */
class FileSecureStorage(private val directory: Path) : SecureStorage {

    private val file: Path = directory.resolve(FILE_NAME)
    private val lock = Mutex()

    override suspend fun put(key: String, value: String) = edit { it.setProperty(key, value) }

    override suspend fun get(key: String): String? = lock.withLock {
        withContext(Dispatchers.IO) { read().getProperty(key) }
    }

    override suspend fun remove(key: String) = edit { it.remove(key) }

    override suspend fun clear() = lock.withLock {
        withContext(Dispatchers.IO) { file.deleteIfExists() }
        Unit
    }

    private suspend fun edit(change: (Properties) -> Unit) = lock.withLock {
        withContext(Dispatchers.IO) {
            val values = read()
            change(values)
            write(values)
        }
    }

    private fun read(): Properties = Properties().apply {
        if (file.exists()) file.inputStream().use(::load)
    }

    /** Written next to the file, then moved over it, so it is never half written. */
    private fun write(values: Properties) {
        ownerOnly(Files.createDirectories(directory), "rwx------")
        val temp = Files.createTempFile(directory, "secure-store", ".tmp")
        ownerOnly(temp, "rw-------")
        temp.outputStream().use { values.store(it, null) }
        Files.move(temp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
    }

    private fun ownerOnly(path: Path, permissions: String) {
        if (path.fileSystem.supportedFileAttributeViews().contains("posix")) {
            Files.setPosixFilePermissions(path, PosixFilePermissions.fromString(permissions))
        }
    }

    companion object {
        const val FILE_NAME = "secure-store.properties"
    }
}
