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
 * New tokens arrive through [AppMessagingService.onNewToken].
 */
class FcmPushTokens(private val context: Context) : PushTokenSource {

    override val tokens: Flow<String?> = flow {
        emit(if (notificationsAllowed()) currentToken() else null)
        FcmTokenUpdates.tokens.collect { token -> emit(token.takeIf { notificationsAllowed() }) }
    }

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

/** Hands tokens from [AppMessagingService] to [FcmPushTokens]. */
internal object FcmTokenUpdates {
    val tokens = MutableSharedFlow<String>(extraBufferCapacity = 1, onBufferOverflow = BufferOverflow.DROP_OLDEST)
}
