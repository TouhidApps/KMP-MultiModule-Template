package bd.kmp.notification.domain

import bd.kmp.common.push.PushEvent
import bd.kmp.common.push.PushEventReporter
import bd.kmp.common.push.PushTaps
import bd.kmp.notification.domain.model.PushAction
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.mapNotNull

/**
 * Turns pushes tapped in the tray into actions, once each, and reports them
 * as `opened` (the server then also marks them read). Taps that aren't one of
 * our pushes are dropped.
 */
class PushTapHandler(private val taps: PushTaps, private val reporter: PushEventReporter) {
    val actions: Flow<PushAction> = taps.pending.filterNotNull().mapNotNull { data ->
        taps.consume(data)
        PushActions.fromPushData(data)?.let { tapped ->
            reporter.report(tapped.pushId, PushEvent.Opened)
            tapped.action
        }
    }
}
