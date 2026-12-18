package bd.kmp.core.firebase

import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage

/**
 * Declared in app/androidApp's manifest. Android pushes are data-only
 * (docs/features/push.md), so this shows them itself and reports them
 * received; new tokens go to device registration.
 */
class AppMessagingService : FirebaseMessagingService() {

    override fun onNewToken(token: String) {
        FcmTokenUpdates.changed()
    }

    override fun onMessageReceived(message: RemoteMessage) {
        val data = message.data
        if (data[PushIntents.PUSH_ID].isNullOrBlank()) return
        PushNotifications.show(this, data)
        PushMessages.onReceived(data)
    }
}

/** Set once by the app (MyApp) to report pushes as received. */
object PushMessages {
    @Volatile
    var onReceived: (Map<String, String>) -> Unit = {}

    /** The name of the notification channel in the phone's settings. */
    @Volatile
    var channelName: String = "Notifications"
}
