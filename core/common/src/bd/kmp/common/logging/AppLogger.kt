package bd.kmp.common.logging

/**
 * The one logging entry point. Bind [ConsoleLogger] when
 * `AppEnvironment.isDebug` and [NoOpLogger] otherwise, so PROD builds never
 * print requests, tokens or user data. Use it instead of `println`.
 */
interface AppLogger {
    fun debug(tag: String, message: String)

    /** Something went wrong as it can (no connection, a refused call): printed, never reported. */
    fun warn(tag: String, message: String) = debug(tag, message)

    /** A developer must look at this: printed, and reported to the server by [ReportingLogger]. */
    fun error(tag: String, message: String, throwable: Throwable? = null)
}

object NoOpLogger : AppLogger {
    override fun debug(tag: String, message: String) = Unit
    override fun error(tag: String, message: String, throwable: Throwable?) = Unit
}

object ConsoleLogger : AppLogger {
    override fun debug(tag: String, message: String) {
        println("D/$tag: $message")
    }

    override fun warn(tag: String, message: String) {
        println("W/$tag: $message")
    }

    override fun error(tag: String, message: String, throwable: Throwable?) {
        println("E/$tag: $message${throwable?.let { "\n" + it.stackTraceToString() }.orEmpty()}")
    }
}
