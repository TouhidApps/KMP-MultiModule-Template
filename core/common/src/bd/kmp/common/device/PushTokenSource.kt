package bd.kmp.common.device

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flowOf

/**
 * This install's push (FCM) token: the current one, then each new one. Null
 * while there is none or the user doesn't allow notifications. Each platform
 * binds its own; [NoPushTokens] where push isn't set up.
 */
interface PushTokenSource {
    val tokens: Flow<String?>
}

object NoPushTokens : PushTokenSource {
    override val tokens: Flow<String?> = flowOf(null)
}
