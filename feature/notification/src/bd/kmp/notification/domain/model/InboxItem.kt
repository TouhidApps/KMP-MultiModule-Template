package bd.kmp.notification.domain.model

import kotlin.time.Instant

/** One push in the notification list, in the app's language. */
data class InboxItem(
    val id: String,
    val title: String,
    val body: String,
    /** Always https; null without an image. */
    val imageUrl: String?,
    val action: PushAction,
    /** Null when the server sent a time we can't read. */
    val sentAt: Instant?,
    val isRead: Boolean,
)
