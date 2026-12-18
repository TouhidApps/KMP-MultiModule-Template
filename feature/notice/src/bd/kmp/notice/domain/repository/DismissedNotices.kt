package bd.kmp.notice.domain.repository

/** The notices the user closed, kept on the device. */
interface DismissedNotices {
    fun ids(): Set<String>
    fun dismiss(id: String)
}
