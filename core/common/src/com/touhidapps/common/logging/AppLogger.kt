package com.touhidapps.common.logging

/**
 * The one logging entry point. Bind [ConsoleLogger] when
 * `AppEnvironment.isDebug` and [NoOpLogger] otherwise, so PROD builds never
 * print requests, tokens or user data. Use it instead of `println`.
 */
interface AppLogger {
    fun debug(tag: String, message: String)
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

    override fun error(tag: String, message: String, throwable: Throwable?) {
        println("E/$tag: $message${throwable?.let { "\n" + it.stackTraceToString() }.orEmpty()}")
    }
}
