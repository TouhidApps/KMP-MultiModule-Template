package bd.kmp.user.domain.model

/**
 * The signed-in account as its owner sees it.
 *
 * @param hasPassword false for accounts that sign in only with codes, Google
 *   or Apple: they set a first password without the current one, and confirm
 *   deletion with an emailed code.
 */
data class Profile(
    val id: String,
    val email: String,
    val name: String?,
    val hasPassword: Boolean,
    val photoUrl: String?,
)
