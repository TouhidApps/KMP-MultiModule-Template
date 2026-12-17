package bd.kmp.user.domain

/** The backend's rules, checked first so a mistake needs no round trip. */
internal object UserValidator {
    const val NAME_MAX_CHARS = 100
    const val PHOTO_MAX_BYTES = 5 * 1024 * 1024
    private const val PASSWORD_MIN_CHARS = 8
    private const val PASSWORD_MAX_CHARS = 128
    private val EMAIL = Regex("^[^@\\s]+@[^@\\s]+\\.[^@\\s]+$")
    private val CODE = Regex("^\\d{6}$")

    fun isValidEmail(email: String) = EMAIL.matches(email)
    fun isValidPassword(password: String) = password.length in PASSWORD_MIN_CHARS..PASSWORD_MAX_CHARS
    fun isValidCode(code: String) = CODE.matches(code)
}
