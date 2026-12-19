package bd.kmp.ui.nav

import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.distinctUntilChanged
import bd.kmp.ui.analytics.analyticsName
import androidx.compose.runtime.getValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Surface
import androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.compose.material3.adaptive.layout.calculatePaneScaffoldDirective
import androidx.compose.material3.adaptive.navigation3.rememberListDetailSceneStrategy
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.navigation3.rememberViewModelStoreNavEntryDecorator
import androidx.navigation3.runtime.NavBackStack
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.rememberNavBackStack
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.scene.DialogSceneStrategy
import androidx.navigation3.ui.NavDisplay
import bd.kmp.common.localization.Strings
import bd.kmp.ui.LocalizationManager
import bd.kmp.ui.env.LocalAppEnvironment
import bd.kmp.ui.theme.AppScaffold

val LocalNavigator = staticCompositionLocalOf<(Route) -> Unit> {
    error("LocalNavigator not provided")
}

val LocalStrings = staticCompositionLocalOf<Strings> {
    error("LocalStrings not provided")
}

/**
 * The app's navigation host. Each entry gets its own ViewModelStore (through
 * [rememberViewModelStoreNavEntryDecorator]), so a screen's ViewModel is
 * created once, survives recomposition and rotation, and is cleared when the
 * screen leaves the back stack. Features get it with `koinViewModel()`.
 * Expects AppTheme and LocalAppEnvironment from the caller (App.kt).
 * [overlay] is drawn above every screen and can navigate (e.g. the
 * "session ended" dialog).
 */
@OptIn(ExperimentalMaterial3AdaptiveApi::class)
@Composable
fun MainNavigation(
    appEntryProvider: (NavKey) -> NavEntry<NavKey>,
    overlay: @Composable () -> Unit = {},
    /** Icons at the end of the top bar (the app puts the notification bell here). */
    topBarActions: @Composable RowScope.() -> Unit = {},
    /** Above the screens, under the top bar (the app puts the offline banner here). */
    banner: @Composable () -> Unit = {},
    /** Called with the screen's analytics name each time the top screen changes. */
    onScreenChange: (String) -> Unit = {},
) {

    val backStack = rememberNavBackStack(navSavedStateConfig, Route.Home)
    val latestOnScreenChange by rememberUpdatedState(onScreenChange)
    LaunchedEffect(backStack) {
        snapshotFlow { (backStack.lastOrNull() as? Route)?.analyticsName }
            .filterNotNull()
            .distinctUntilChanged()
            .collect { latestOnScreenChange(it) }
    }
    val strings = LocalizationManager.strings
    val appTitle = backStack.lastOrNull().screenTitle(strings) + LocalAppEnvironment.current.titleSuffix

    // No horizontal space between the panes. See b/418201867.
    val windowAdaptiveInfo = currentWindowAdaptiveInfoV2()
    val directive = remember(windowAdaptiveInfo) {
        calculatePaneScaffoldDirective(windowAdaptiveInfo).copy(horizontalPartitionSpacerSize = 0.dp)
    }

    // Two panes when there is room, then list-detail, then a single pane.
    val sceneStrategies = listOf(
        rememberTwoPaneSceneStrategy<NavKey>(),
        rememberListDetailSceneStrategy<NavKey>(directive = directive),
        remember { DialogSceneStrategy<NavKey>() },
    )

    CompositionLocalProvider(
        LocalNavigator provides { route -> backStack.toRoute(route) },
        LocalStrings provides strings,
    ) {
        Surface(modifier = Modifier.fillMaxSize()) {
            AppScaffold(appTitle = appTitle, backStack = backStack, actions = topBarActions) { paddingValues ->
                Column(modifier = Modifier.padding(paddingValues)) {
                    banner()
                    NavDisplay(
                        backStack = backStack,
                        sceneStrategies = sceneStrategies,
                        onBack = { backStack.toRoute(Route.Back) },
                        entryDecorators = listOf(
                            rememberSaveableStateHolderNavEntryDecorator(),
                            rememberViewModelStoreNavEntryDecorator(),
                        ),
                        entryProvider = appEntryProvider,
                        transitionSpec = {
                            slideInHorizontally(initialOffsetX = { it }) togetherWith
                                slideOutHorizontally(targetOffsetX = { -it })
                        },
                        popTransitionSpec = {
                            slideInHorizontally(initialOffsetX = { -it }) togetherWith
                                slideOutHorizontally(targetOffsetX = { it })
                        },
                        predictivePopTransitionSpec = {
                            slideInHorizontally(initialOffsetX = { -it }) togetherWith
                                slideOutHorizontally(targetOffsetX = { it })
                        },
                    )
                }
            }
        }
        overlay()
    }
}

/** Applies a navigation request to the back stack. */
fun NavBackStack<NavKey>.toRoute(route: Route) {
    when (route) {
        is Route.Back -> if (size > 1) removeLastOrNull()
        is Route.Home -> removeAll { it != Route.Home }
        else -> if (!contains(route)) add(route)
    }
}

fun NavBackStack<NavKey>.isItHome(): Boolean = size == 1 && first() == Route.Home
