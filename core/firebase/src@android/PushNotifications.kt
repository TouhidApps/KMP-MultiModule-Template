package bd.kmp.core.firebase

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build

private const val CHANNEL_ID = "pushes"
private const val MAX_TITLE = 65
private const val MAX_BODY = 240

/** Builds the tray notification for a data-only push; a tap opens the app with its data. */
internal object PushNotifications {

    fun show(context: Context, data: Map<String, String>) {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N && !manager.areNotificationsEnabled()) return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL_ID, PushMessages.channelName, NotificationManager.IMPORTANCE_HIGH),
            )
        }
        val pushId = data.getValue(PushIntents.PUSH_ID)
        val body = data["body"].orEmpty().take(MAX_BODY)
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(context, CHANNEL_ID)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(context).setPriority(Notification.PRIORITY_HIGH)
        }
        val notification = builder
            // The launcher icon; replace it with a white silhouette for a cleaner status bar.
            .setSmallIcon(context.applicationInfo.icon)
            .setContentTitle(data["title"].orEmpty().take(MAX_TITLE))
            .setContentText(body)
            .setStyle(Notification.BigTextStyle().bigText(body))
            .setAutoCancel(true)
            .setContentIntent(tapIntent(context, data, pushId))
            .build()
        manager.notify(pushId.hashCode(), notification)
    }

    private fun tapIntent(context: Context, data: Map<String, String>, pushId: String): PendingIntent? {
        val launch = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: return null
        launch.flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
        PushIntents.put(launch, data)
        return PendingIntent.getActivity(
            context,
            pushId.hashCode(),
            launch,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }
}
