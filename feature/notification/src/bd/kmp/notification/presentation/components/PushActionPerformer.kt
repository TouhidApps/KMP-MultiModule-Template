package bd.kmp.notification.presentation.components

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalUriHandler
import bd.kmp.common.push.StoreLink
import bd.kmp.notification.domain.model.AppPage
import bd.kmp.notification.domain.model.PushAction
import bd.kmp.ui.nav.Route
import bd.kmp.ui.rememberScreenEnv
import org.koin.compose.getKoin

/** The route each page opens; [param] is the notice id for [AppPage.NoticeDetails]. */
internal fun AppPage.route(param: String?): Route = when (this) {
    AppPage.Home -> Route.Home
    AppPage.Notices -> Route.Notices
    AppPage.NoticeDetails -> param?.let { Route.NoticeDetails(it) } ?: Route.Notices
    AppPage.Profile -> Route.Profile
    AppPage.Settings -> Route.Settings
    AppPage.More -> Route.More
}

/** Runs a [PushAction]: navigates, or opens a web page or the store in the browser. */
@Composable
internal fun rememberPushActionPerformer(): (PushAction) -> Unit {
    val env = rememberScreenEnv()
    val uriHandler = LocalUriHandler.current
    val koin = getKoin()
    return remember(env, uriHandler, koin) {
        { action ->
            when (action) {
                PushAction.OpenList -> env.navigate(Route.Notification)
                is PushAction.OpenPage -> env.navigate(action.page.route(action.param))
                is PushAction.OpenWeb -> uriHandler.openUri(action.url)
                PushAction.UpdateApp -> koin.getOrNull<StoreLink>()?.url()
                    ?.let(uriHandler::openUri)
                    ?: env.navigate(Route.Notification)
            }
        }
    }
}
