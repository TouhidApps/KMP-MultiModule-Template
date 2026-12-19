package bd.kmp.common.logging

/** Where errors a developer must look at are sent (the server's app errors, Crashlytics...). */
fun interface ErrorReporter {
    fun report(tag: String, message: String, throwable: Throwable?)
}

/**
 * The app's [AppLogger]: prints to [console] as before, and sends every
 * [error] (masked) to [reporter]. Debug lines and warnings are never sent:
 * expected failures such as no connection must be logged with [warn].
 */
class ReportingLogger(
    private val console: AppLogger,
    private val reporter: ErrorReporter,
) : AppLogger {

    override fun debug(tag: String, message: String) = console.debug(tag, message)

    override fun warn(tag: String, message: String) = console.warn(tag, message)

    override fun error(tag: String, message: String, throwable: Throwable?) {
        console.error(tag, message, throwable)
        reporter.report(tag, LogRedactor.redact(message), throwable)
    }
}
