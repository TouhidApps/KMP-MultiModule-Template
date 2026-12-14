package com.touhidapps.flowers.presentation.flowerList

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.touhidapps.flowers.domain.model.FlowerModel
import com.touhidapps.ui.customUI.ErrorWithRetry
import com.touhidapps.ui.customUI.MyAsyncImage
import com.touhidapps.ui.error.message
import com.touhidapps.ui.customUI.ProgressUi
import com.touhidapps.ui.nav.Route
import com.touhidapps.ui.rememberScreenEnv

@Composable
fun FlowerListScreen(contract: FlowerListContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()

    LaunchedEffect(contract) {
        contract.actions.collect { action ->
            when (action) {
                is FlowerListActions.OpenDetails -> env.navigate(Route.FlowerDetails(flowerId = action.flowerId))
            }
        }
    }

    Box(
        modifier = Modifier.fillMaxSize(),
        contentAlignment = Alignment.Center
    ) {
        val error = state.error
        if (error != null) {
            ErrorWithRetry(
                message = env.strings.message(error),
                retryText = env.strings.tryAgain,
                onRetry = { contract.onEvent(FlowerListEvents.Retry) },
            )
        } else {
            FlowerList(
                items = state.flowers,
                onItemClick = { contract.onEvent(FlowerListEvents.FlowerClicked(it.id)) },
            )
        }
        ProgressUi(state.isLoading)
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun FlowerList(
    items: List<FlowerModel>,
    onItemClick: (FlowerModel) -> Unit
) {
    val env = rememberScreenEnv()

    LazyColumn(
        modifier = Modifier.fillMaxSize()
    ) {
        if (items.isNotEmpty()) {
            stickyHeader {

                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(Color(0xFF37474F)) // Dark gray-blue
                        .padding(12.dp)
                ) {
                    Text(
                        text = "${env.strings.totalItemShowing}: ${items.size}",
                        color = Color(0xFF4CAF50), // Green
                        fontWeight = FontWeight.Bold
                    )
                }

            }
        }

        items(items, key = { it.id }) { item ->
            Card(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { onItemClick(item) },
                shape = RoundedCornerShape(12.dp)
            ) {
                Row(
                    modifier = Modifier.padding(12.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {

                    MyAsyncImage(item.imageUrl, item.details)

                    Column(
                        modifier = Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {

                        Text(
                            text = item.name,
                            style = MaterialTheme.typography.titleMedium
                        )

                        Text(
                            text = item.details,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis
                        )

                        Text(
                            text = if (item.isActive) env.strings.active else env.strings.inactive,
                            style = MaterialTheme.typography.labelSmall,
                            color = if (item.isActive)
                                MaterialTheme.colorScheme.primary
                            else
                                MaterialTheme.colorScheme.error
                        )

                    }

                }
            }
        }

    }
}