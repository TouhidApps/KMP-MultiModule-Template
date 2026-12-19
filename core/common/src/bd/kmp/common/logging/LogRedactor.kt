package bd.kmp.common.logging

/**
 * Masks what looks personal or secret before a log line leaves the device.
 * A safety net only: never log personal data in the first place.
 */
object LogRedactor {

    private const val MASK = "***"

    private val rules: List<Pair<Regex, String>> = listOf(
        Regex("(?i)bearer\\s+[A-Za-z0-9._~+/=-]+") to "Bearer $MASK",
        Regex("eyJ[A-Za-z0-9_-]+\\.[A-Za-z0-9_-]+\\.[A-Za-z0-9_-]+") to MASK,
        Regex("[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\\.[A-Za-z]{2,}") to MASK,
        Regex("(?i)(password|passwd|secret|token)=[^\\s&]+") to "$1=$MASK",
        Regex("(?i)(\"?(?:password|secret|token)\"?\\s*:\\s*)\"[^\"]*\"") to "$1$MASK",
        Regex("\\?[^\\s#]+") to "?$MASK",
        Regex("\\b\\d{1,3}(?:\\.\\d{1,3}){3}\\b") to MASK,
        Regex("\\+?\\d[\\d -]{7,}\\d") to MASK,
    )

    fun redact(text: String): String = rules.fold(text) { acc, (pattern, mask) -> pattern.replace(acc, mask) }
}
