package bd.kmp.auth.domain.model

/** The signed-in user, as the backend knows them. */
data class AuthUser(
    val id: String,
    val email: String,
    val name: String?,
)
