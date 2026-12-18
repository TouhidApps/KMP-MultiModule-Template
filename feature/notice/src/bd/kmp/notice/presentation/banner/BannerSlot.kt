package bd.kmp.notice.presentation.banner

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.notice.domain.model.BannerLink
import bd.kmp.notice.domain.model.BannerPlacement
import bd.kmp.ui.customUI.PromoBannerItem
import bd.kmp.ui.customUI.PromoBannerPager
import bd.kmp.ui.rememberScreenEnv
import org.koin.compose.viewmodel.koinViewModel
import org.koin.core.parameter.parametersOf

/** The live banners for [placement], turning when there are several. Nothing when there are none. */
@Composable
fun BannerSlot(placement: BannerPlacement, modifier: Modifier = Modifier) {
    val contract: BannerSlotContract = koinViewModel<BannerSlotViewModel>(key = "banners-${placement.apiValue}") {
        parametersOf(placement)
    }
    val state by contract.state.collectAsStateWithLifecycle()
    val env = rememberScreenEnv()
    val uriHandler = LocalUriHandler.current

    LaunchedEffect(contract) {
        contract.actions.collect { action ->
            when (action) {
                is BannerSlotActions.Open -> when (val link = action.link) {
                    is BannerLink.Web -> uriHandler.openUri(link.url)
                    // A screen this build doesn't have does nothing.
                    is BannerLink.Screen -> routeFor(link.path)?.let { env.navigate(it) }
                }
            }
        }
    }

    if (state.banners.isEmpty()) return
    val items = state.banners.map { banner ->
        PromoBannerItem(
            id = banner.id,
            imageUrl = banner.imageUrl,
            description = banner.title,
            onClick = banner.link?.let { { contract.onEvent(BannerSlotEvents.Click(banner)) } },
        )
    }
    PromoBannerPager(items, placement.aspectRatio, modifier.padding(horizontal = 16.dp, vertical = 8.dp))
}
