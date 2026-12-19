package bd.kmp.common.crash

import kotlin.experimental.ExperimentalNativeApi

@OptIn(ExperimentalNativeApi::class)
actual fun installCrashHandler(onCrash: (Throwable) -> Unit) {
    val previous = getUnhandledExceptionHook()
    setUnhandledExceptionHook { throwable ->
        runCatching { onCrash(throwable) }
        previous?.invoke(throwable) ?: terminateWithUnhandledException(throwable)
    }
}
