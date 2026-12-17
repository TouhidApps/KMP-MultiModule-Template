package bd.kmp.auth.domain

/** The same limits the server checks, so most mistakes never leave the phone. */
object AuthValidator {
    private const val MAX_EMAIL = 254
    private val EMAIL = Regex("^[^@\\s]+@[^@\\s]+\\.[^@\\s]+$")
    private val CODE = Regex("^\\d{6}$")
    val PASSWORD_LENGTH = 8..128
    const val CODE_LENGTH = 6

    fun isEmail(email: String) = email.length <= MAX_EMAIL && EMAIL.matches(email)
    fun isPassword(password: String) = password.length in PASSWORD_LENGTH
    fun isCode(code: String) = CODE.matches(code)
}
