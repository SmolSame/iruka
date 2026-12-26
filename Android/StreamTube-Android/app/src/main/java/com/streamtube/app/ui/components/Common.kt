package com.streamtube.app.ui.components

import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Handler
import android.os.Looper
import androidx.compose.ui.platform.LocalContext
import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.icons.Lucide
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import com.streamtube.app.ui.theme.StreamTubeTheme
import com.streamtube.app.ui.look.Iruka
import com.streamtube.app.ui.look.glass
import com.streamtube.app.ui.look.glider
import com.streamtube.app.ui.look.rememberGlider
import com.streamtube.app.ui.look.slab
import com.streamtube.app.ui.look.tinted
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.positionInParent
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filter

/** Moving highlight used by loading placeholders. */
fun Modifier.shimmer(shape: androidx.compose.ui.graphics.Shape = RoundedCornerShape(8.dp)): Modifier = composed {
    val base = StreamTubeTheme.extra.skeleton
    val transition = rememberInfiniteTransition(label = "shimmer")
    val x by transition.animateFloat(
        initialValue = -1f, targetValue = 2f,
        animationSpec = infiniteRepeatable(tween(1300, easing = LinearEasing), RepeatMode.Restart),
        label = "shimmerX",
    )
    val width = with(LocalDensity.current) { 600.dp.toPx() }
    val highlight = base.copy(alpha = (base.alpha * 2.2f).coerceAtMost(1f))
    this.clip(shape).background(
        Brush.linearGradient(
            colors = listOf(base, highlight, base),
            start = Offset(x * width - width / 2, 0f),
            end = Offset(x * width + width / 2, 0f),
        )
    )
}

@Composable
fun Avatar(url: String?, size: Dp, modifier: Modifier = Modifier, onClick: (() -> Unit)? = null) {
    val m = modifier.size(size).clip(CircleShape).background(StreamTubeTheme.extra.skeleton)
        .let { if (onClick != null) it.clickable(onClick = onClick) else it }
    AsyncImage(model = url, contentDescription = null, contentScale = ContentScale.Crop, modifier = m)
}

/** A row of tabs on one piece of glass; the highlight flows to the chosen one. */
@Composable
fun ChipRow(
    labels: List<String>,
    selected: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(horizontal = 12.dp),
) {
    val p = Iruka.pal
    val glider = rememberGlider()
    val scroll = rememberScrollState()
    val density = LocalDensity.current
    var wide by remember { mutableIntStateOf(0) }
    val places = remember(labels) { HashMap<Int, IntRange>() }
    // The chosen one, and a bit of its neighbour, comes into sight.
    LaunchedEffect(selected, labels, wide) {
        val at = places[selected] ?: return@LaunchedEffect
        val room = with(density) { 56.dp.roundToPx() }
        if (at.first - room < scroll.value) scroll.animateScrollTo((at.first - room).coerceAtLeast(0))
        else if (at.last + room > scroll.value + wide) scroll.animateScrollTo(at.last + room - wide)
    }
    Box(modifier.padding(contentPadding)) {
        Row(
            Modifier.glass().onSizeChanged { wide = it.width }.clip(CircleShape).horizontalScroll(scroll).padding(4.dp).glider(glider, p.chosen, 100.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            labels.forEachIndexed { i, label ->
                val chosen = i == selected
                val ink by androidx.compose.animation.animateColorAsState(if (chosen) p.onChosen else p.text, tween(200), label = "tabInk")
                Box(
                    with(glider) { Modifier.mark(chosen) }
                        .onGloballyPositioned { places[i] = it.positionInParent().x.toInt().let { x -> x..x + it.size.width } }
                        .pressable(onClick = { onSelect(i) }, sink = 0.94f, corner = 100.dp, highlight = !chosen, role = androidx.compose.ui.semantics.Role.Tab)
                        .padding(horizontal = 14.dp, vertical = 7.dp),
                ) { Text(label, style = MaterialTheme.typography.labelLarge, color = ink, maxLines = 1) }
            }
        }
    }
}

/** One chip that stands by itself in a page. */
@Composable
fun Chip(label: String, selected: Boolean, leading: ImageVector? = null, onClick: () -> Unit) {
    val p = Iruka.pal
    val ink = if (selected) p.onChosen else p.text
    Row(
        Modifier.pressable(onClick = onClick, sink = 0.93f, corner = 100.dp, highlight = false)
            .then(if (selected) Modifier.tinted(p.chosen) else Modifier.slab(100.dp))
            .padding(horizontal = 14.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leading != null) {
            Icon(leading, null, Modifier.size(17.dp), tint = ink)
            Spacer(Modifier.width(6.dp))
        }
        Text(label, style = MaterialTheme.typography.labelLarge, color = ink, maxLines = 1)
    }
}

@Composable
fun ErrorState(message: String, modifier: Modifier = Modifier, onRetry: (() -> Unit)? = null) {
    if (onRetry != null) RetryWhenOnline(onRetry)
    StateMessage(Lucide.CloudOff, tr("Something went wrong"), message, modifier, if (onRetry != null) tr("Retry") else null, onRetry)
}

/** Where something failed without a connection: tries once more by itself when the connection is back. */
@Composable
fun RetryWhenOnline(onRetry: () -> Unit) {
    val context = LocalContext.current
    val retry by rememberUpdatedState(onRetry)
    DisposableEffect(Unit) {
        val net = context.getSystemService(ConnectivityManager::class.java)
        fun online(caps: NetworkCapabilities?) = caps?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) == true
        // online already: the connection is not what failed
        if (net == null || online(net.getNetworkCapabilities(net.activeNetwork))) return@DisposableEffect onDispose { }
        var waiting = true
        val watch = object : ConnectivityManager.NetworkCallback() {
            override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
                if (waiting && online(caps)) { waiting = false; retry() }
            }
        }
        net.registerDefaultNetworkCallback(watch, Handler(Looper.getMainLooper()))
        onDispose { waiting = false; net.unregisterNetworkCallback(watch) }
    }
}

@Composable
fun StateMessage(
    icon: ImageVector,
    title: String,
    message: String? = null,
    modifier: Modifier = Modifier,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
) {
    Column(
        modifier.fillMaxWidth().padding(horizontal = 32.dp, vertical = 48.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(
            Modifier.size(84.dp).slab(100.dp),
            contentAlignment = Alignment.Center,
        ) { Icon(icon, null, Modifier.size(34.dp), tint = Iruka.pal.accent) }
        Spacer(Modifier.height(20.dp))
        Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center)
        if (!message.isNullOrBlank()) {
            Spacer(Modifier.height(6.dp))
            Text(message, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
        }
        if (actionLabel != null && onAction != null) {
            Spacer(Modifier.height(20.dp))
            Row(
                Modifier.pressable(onClick = onAction, sink = 0.95f, corner = 100.dp, highlight = false).tinted(Iruka.pal.accent).padding(horizontal = 18.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (actionLabel == "Retry") { Icon(Lucide.RefreshCw, null, Modifier.size(17.dp), tint = Iruka.pal.onAccent); Spacer(Modifier.width(8.dp)) }
                Text(actionLabel, style = MaterialTheme.typography.labelLarge, color = Iruka.pal.onAccent)
            }
        }
    }
}

@Composable
fun FullScreenState(content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { content() }
}

@Composable
fun SectionHeader(title: String, modifier: Modifier = Modifier, action: String? = null, onAction: (() -> Unit)? = null) {
    Row(
        modifier.fillMaxWidth().padding(start = 16.dp, end = 8.dp, top = 16.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(title, style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
        if (action != null && onAction != null) {
            Text(
                action, style = MaterialTheme.typography.labelLarge,
                modifier = Modifier.pressable(onClick = onAction, sink = 0.94f, corner = 100.dp, highlight = false).slab(100.dp).padding(horizontal = 14.dp, vertical = 7.dp),
            )
        }
    }
}

/** Calls [onLoadMore] when the list is within a few items of its end. */
@Composable
fun LazyListState.OnNearEnd(buffer: Int = 5, onLoadMore: () -> Unit) {
    val latest by rememberUpdatedState(onLoadMore)
    val near by remember {
        derivedStateOf {
            val info = layoutInfo
            val last = info.visibleItemsInfo.lastOrNull()?.index ?: 0
            info.totalItemsCount > 0 && last >= info.totalItemsCount - 1 - buffer
        }
    }
    LaunchedEffect(this) { snapshotFlow { near }.distinctUntilChanged().filter { it }.collect { latest() } }
}

@Composable
fun LazyGridState.OnNearEnd(buffer: Int = 6, onLoadMore: () -> Unit) {
    val latest by rememberUpdatedState(onLoadMore)
    val near by remember {
        derivedStateOf {
            val info = layoutInfo
            val last = info.visibleItemsInfo.lastOrNull()?.index ?: 0
            info.totalItemsCount > 0 && last >= info.totalItemsCount - 1 - buffer
        }
    }
    LaunchedEffect(this) { snapshotFlow { near }.distinctUntilChanged().filter { it }.collect { latest() } }
}

/**
 * Pull to refresh whose spinner shows below the screen's top bar (which overlays the list), and
 * stays while the refresh runs, like YouTube's.
 */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@androidx.compose.runtime.Composable
fun RefreshBox(
    refreshing: Boolean,
    onRefresh: () -> Unit,
    topInset: androidx.compose.ui.unit.Dp,
    modifier: Modifier = Modifier,
    content: @androidx.compose.runtime.Composable androidx.compose.foundation.layout.BoxScope.() -> Unit,
) {
    val state = androidx.compose.material3.pulltorefresh.rememberPullToRefreshState()
    androidx.compose.material3.pulltorefresh.PullToRefreshBox(
        isRefreshing = refreshing, onRefresh = onRefresh, modifier = modifier, state = state,
        indicator = {
            androidx.compose.material3.pulltorefresh.PullToRefreshDefaults.Indicator(
                state = state, isRefreshing = refreshing,
                modifier = Modifier.align(androidx.compose.ui.Alignment.TopCenter).padding(top = topInset),
                containerColor = androidx.compose.material3.MaterialTheme.colorScheme.surfaceContainerHigh,
                color = androidx.compose.material3.MaterialTheme.colorScheme.primary,
            )
        },
        content = content,
    )
}
