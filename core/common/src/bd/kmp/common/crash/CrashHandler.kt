package bd.kmp.common.crash

/**
 * Calls [onCrash] with an uncaught exception, then lets the app die as it
 * would have. [onCrash] runs on the crashing thread: save, never send.
 * The browser has no such hook, so on the web it does nothing.
 */
expect fun installCrashHandler(onCrash: (Throwable) -> Unit)
