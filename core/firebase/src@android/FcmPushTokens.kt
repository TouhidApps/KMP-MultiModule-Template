package bd.kmp.core.firebase

import android.app.NotificationManager
import android.content.Context
import android.os.Build
import bd.kmp.common.device.PushTokenSource
import com.google.firebase.messaging.FirebaseMessaging
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume

/**
 * The FCM token, while the user allows notifications. Bind it only when the
 * environment has a Firebase project (Firebase must be initialised).
 * It is read again when Firebase gives a new token ([AppMessagingService.onNewToken])
 * and when the user answers the permission prompt ([notificationPermissionChanged]).
 */
class FcmPushTokens(private val context: Context) : PushTokenSource {

    override val tokens: Flow<String?> = flow {
        emit(read())
        FcmTokenUpdates.changes.collect { emit(read()) }
    }

    private suspend fun read(): String? = if (notificationsAllowed()) currentToken() else null

    private fun notificationsAllowed(): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.N ||
            context.getSystemService(NotificationManager::class.java)?.areNotificationsEnabled() == true

    /** Null when Play services can't give a token (no network, no Play services). */
    private suspend fun currentToken(): String? = try {
        suspendCancellableCoroutine { continuation ->
            FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
                continuation.resume(if (task.isSuccessful) task.result else null)
            }
        }
    } catch (e: CancellationException) {
        throw e
    } catch (e: IllegalStateException) {
        null // Firebase isn't initialised in this build.
    }
}

/** Tells [FcmPushTokens] to read the token again. */
internal object FcmTokenUpdates {
    val changes = MutableSharedFlow<Unit>(extraBufferCapacity = 1, onBufferOverflow = BufferOverflow.DROP_OLDEST)

    fun changed() {
        changes.tryEmit(Unit)
    }
}

/** Call after the notification permission prompt, so the token is sent or withdrawn. */
fun notificationPermissionChanged() = FcmTokenUpdates.changed()
