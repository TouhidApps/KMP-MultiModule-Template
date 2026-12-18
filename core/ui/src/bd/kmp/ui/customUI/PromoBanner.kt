package bd.kmp.ui.customUI

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds

/** One promo picture. [description] is read by screen readers; [onClick] null means no link. */
data class PromoBannerItem(
    val id: String,
    val imageUrl: String,
    val description: String,
    val onClick: (() -> Unit)?,
)

/** A banner picture at a fixed [aspectRatio] (width / height), clickable when it has a link. */
@Composable
fun PromoBanner(item: PromoBannerItem, aspectRatio: Float, modifier: Modifier = Modifier) {
    val click = item.onClick
    Surface(
        shape = MaterialTheme.shapes.large,
        tonalElevation = 1.dp,
        modifier = modifier
            .fillMaxWidth()
            .aspectRatio(aspectRatio)
            .semantics { contentDescription = item.description }
            .then(if (click != null) Modifier.clickable(role = Role.Button, onClick = click) else Modifier),
    ) {
        MyAsyncImage(
            iUrl = item.imageUrl,
            imgDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize().clip(MaterialTheme.shapes.large),
        )
    }
}

/**
 * Banners side by side that turn every [interval], with dots below. One
 * banner shows alone, without dots.
 */
@Composable
fun PromoBannerPager(
    items: List<PromoBannerItem>,
    aspectRatio: Float,
    modifier: Modifier = Modifier,
    interval: Duration = 5.seconds,
) {
    if (items.isEmpty()) return
    if (items.size == 1) {
        PromoBanner(items.single(), aspectRatio, modifier)
        return
    }
    val pager = rememberPagerState { items.size }
    LaunchedEffect(pager, items.size) {
        while (true) {
            delay(interval)
            if (!pager.isScrollInProgress) pager.animateScrollToPage((pager.currentPage + 1) % items.size)
        }
    }
    Column(modifier = modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        HorizontalPager(state = pager, pageSpacing = 12.dp, key = { items[it].id }) { page ->
            PromoBanner(items[page], aspectRatio)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(top = 8.dp)) {
            items.indices.forEach { index ->
                val color = if (index == pager.currentPage) {
                    MaterialTheme.colorScheme.primary
                } else {
                    MaterialTheme.colorScheme.outlineVariant
                }
                Box(Modifier.size(8.dp).background(color, CircleShape))
            }
        }
    }
}
