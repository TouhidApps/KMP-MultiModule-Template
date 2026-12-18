package bd.kmp.core.firebase

import com.google.firebase.messaging.FirebaseMessagingService

/**
 * Declared in app/androidApp's manifest. For now it only passes new tokens on,
 * so the device checks in with them; showing pushes comes with the inbox.
 */
class AppMessagingService : FirebaseMessagingService() {
    override fun onNewToken(token: String) {
        FcmTokenUpdates.tokens.tryEmit(token)
    }
}
