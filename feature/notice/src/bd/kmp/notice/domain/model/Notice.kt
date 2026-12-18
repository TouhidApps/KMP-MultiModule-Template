package bd.kmp.notice.domain.model

import kotlin.time.Instant

enum class NoticeSeverity(val apiValue: String) {
    Info("info"),
    Warning("warning"),

    /** Shown first; the user can't close it. */
    Critical("critical"),
}

/** An announcement from the admin. [bodyMd] is the backend's Markdown subset. */
data class Notice(
    val id: String,
    val severity: NoticeSeverity,
    val dismissible: Boolean,
    val title: String,
    val bodyMd: String,
    val imageUrl: String?,
    val startsAt: Instant?,
    val endsAt: Instant?,
)
