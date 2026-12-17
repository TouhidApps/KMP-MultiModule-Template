package bd.kmp.security

import kotlinx.cinterop.BetaInteropApi
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.alloc
import kotlinx.cinterop.memScoped
import kotlinx.cinterop.ptr
import kotlinx.cinterop.value
import platform.CoreFoundation.CFDictionaryAddValue
import platform.CoreFoundation.CFDictionaryCreateMutable
import platform.CoreFoundation.CFMutableDictionaryRef
import platform.CoreFoundation.CFRelease
import platform.CoreFoundation.CFStringRef
import platform.CoreFoundation.CFTypeRefVar
import platform.CoreFoundation.kCFBooleanTrue
import platform.CoreFoundation.kCFTypeDictionaryKeyCallBacks
import platform.CoreFoundation.kCFTypeDictionaryValueCallBacks
import platform.Foundation.CFBridgingRelease
import platform.Foundation.CFBridgingRetain
import platform.Foundation.NSData
import platform.Foundation.NSString
import platform.Foundation.NSUTF8StringEncoding
import platform.Foundation.create
import platform.Foundation.dataUsingEncoding
import platform.Security.SecItemAdd
import platform.Security.SecItemCopyMatching
import platform.Security.SecItemDelete
import platform.Security.errSecSuccess
import platform.Security.kSecAttrAccessible
import platform.Security.kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
import platform.Security.kSecAttrAccount
import platform.Security.kSecAttrService
import platform.Security.kSecClass
import platform.Security.kSecClassGenericPassword
import platform.Security.kSecMatchLimit
import platform.Security.kSecMatchLimitOne
import platform.Security.kSecReturnData
import platform.Security.kSecValueData

/**
 * iOS: each value is a generic-password item of [service] in the Keychain,
 * readable after the first unlock (so a background refresh works) and never
 * synced or restored to another device (`…ThisDeviceOnly`).
 */
@OptIn(ExperimentalForeignApi::class, BetaInteropApi::class)
class KeychainSecureStorage(private val service: String) : SecureStorage {

    override suspend fun put(key: String, value: String) {
        delete(key)
        val data = NSString.create(string = value).dataUsingEncoding(NSUTF8StringEncoding) ?: return
        withQuery(key) { query ->
            query.put(kSecValueData, data)
            CFDictionaryAddValue(query, kSecAttrAccessible, kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly)
            SecItemAdd(query, null)
        }
    }

    override suspend fun get(key: String): String? = withQuery(key) { query ->
        CFDictionaryAddValue(query, kSecReturnData, kCFBooleanTrue)
        CFDictionaryAddValue(query, kSecMatchLimit, kSecMatchLimitOne)
        memScoped {
            val result = alloc<CFTypeRefVar>()
            if (SecItemCopyMatching(query, result.ptr) != errSecSuccess) return@memScoped null
            val data = CFBridgingRelease(result.value) as? NSData ?: return@memScoped null
            NSString.create(data = data, encoding = NSUTF8StringEncoding)?.toString()
        }
    }

    override suspend fun remove(key: String) = delete(key)

    /** Deletes every item of [service], including ones from earlier launches. */
    override suspend fun clear() {
        val query = newDictionary()
        CFDictionaryAddValue(query, kSecClass, kSecClassGenericPassword)
        query.put(kSecAttrService, service)
        SecItemDelete(query)
        CFRelease(query)
    }

    private fun delete(key: String) {
        withQuery(key) { query -> SecItemDelete(query) }
    }

    /** Adds a Foundation object; the dictionary keeps its own reference. */
    private fun CFMutableDictionaryRef?.put(key: CFStringRef?, value: Any) {
        val ref = CFBridgingRetain(value)
        CFDictionaryAddValue(this, key, ref)
        CFRelease(ref)
    }

    private fun <T> withQuery(key: String, block: (CFMutableDictionaryRef?) -> T): T {
        val query = newDictionary()
        CFDictionaryAddValue(query, kSecClass, kSecClassGenericPassword)
        query.put(kSecAttrService, service)
        query.put(kSecAttrAccount, key)
        return try {
            block(query)
        } finally {
            CFRelease(query)
        }
    }

    private fun newDictionary(): CFMutableDictionaryRef? =
        CFDictionaryCreateMutable(null, 0, kCFTypeDictionaryKeyCallBacks.ptr, kCFTypeDictionaryValueCallBacks.ptr)
}
