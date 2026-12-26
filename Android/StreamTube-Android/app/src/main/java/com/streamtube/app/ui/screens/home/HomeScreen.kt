package com.streamtube.app.ui.screens.home

import com.streamtube.app.ui.icons.Lucide
import androidx.compose.ui.res.stringResource
import com.streamtube.app.R
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import com.streamtube.app.AppContainer
import com.streamtube.app.data.ContentFilter
import com.streamtube.app.data.Kiosk
import com.streamtube.app.data.SearchFilter
import com.streamtube.app.data.model.ContentItem
import com.streamtube.app.data.model.PagedResult
import com.streamtube.app.data.model.VideoItem
import com.streamtube.app.ui.ListState
import com.streamtube.app.ui.LocalContainer
import com.streamtube.app.ui.LocalSettings
import com.streamtube.app.ui.Pager
import com.streamtube.app.ui.components.ChipRow
import com.streamtube.app.ui.components.ContentItemRow
import com.streamtube.app.ui.components.ErrorState
import com.streamtube.app.ui.components.HideOnScrollScaffold
import com.streamtube.app.ui.components.MainTopBar
import com.streamtube.app.ui.components.OnNearEnd
import com.streamtube.app.ui.components.ShortCard
import com.streamtube.app.ui.components.ShortsShelfHeader
import com.streamtube.app.ui.components.StateMessage
import com.streamtube.app.ui.components.VideoCard
import com.streamtube.app.ui.components.VideoCardSkeleton
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn

@Composable
fun HomeScreen() {
    val c = LocalContainer.current
    val vm: HomeViewModel = viewModel { HomeViewModel(c) }
    val settings = LocalSettings.current
    val all by vm.tabs.collectAsState()
    val tabs = if (settings.hideExplore) all.filter { it !is HomeTab.Topic } else all
    var selected by rememberSaveable { mutableIntStateOf(0) }
    if (selected > tabs.lastIndex) selected = 0
    val tab = tabs[selected]
    val gridStates = vm.gridStates
    // Back on Home (or back from the player) after watching something: follow it.
    val lifecycle = androidx.lifecycle.compose.LocalLifecycleOwner.current
    LaunchedEffect(lifecycle) {
        lifecycle.lifecycle.repeatOnLifecycle(androidx.lifecycle.Lifecycle.State.RESUMED) { vm.refreshIfOld() }
    }
    val playing by c.player.state.collectAsState()
    LaunchedEffect(playing.current?.id) { if (playing.current == null) vm.refreshIfOld() }
    com.streamtube.app.ui.OnTabReselect(com.streamtube.app.ui.HomeRoute) {
        val g = gridStates[tab]
        if (g == null || (g.firstVisibleItemIndex == 0 && g.firstVisibleItemScrollOffset == 0)) vm.pager(tab).load(refresh = true)
        else if (g.firstVisibleItemIndex > 12) g.scrollToItem(0) else g.animateScrollToItem(0)
    }

    HideOnScrollScaffold(header = {
        Column {
            MainTopBar()
            ChipRow(tabs.map { tabName(it) }, selected, { selected = it }, Modifier.padding(bottom = 8.dp))
        }
    }) { padding ->
        AnimatedContent(
            targetState = tab,
            transitionSpec = { fadeIn(tween(220, delayMillis = 60)) togetherWith fadeOut(tween(100)) },
            label = "homeTab",
        ) { t ->
            val pager = vm.pager(t)
            LaunchedEffect(t) { pager.load() }
            val state by pager.state.collectAsState()
            val filter by vm.filter.collectAsState()
            val progress by vm.progress.collectAsState()
            FeedGrid(
                gridState = gridStates.getOrPut(t) { androidx.compose.foundation.lazy.grid.LazyGridState() },
                state = state,
                filter = filter,
                progress = progress,
                padding = padding,
                onRefresh = { pager.load(refresh = true) },
                onMore = { pager.loadMore() },
                onRetryMore = { pager.retryMore() },
                emptyTitle = if (t == HomeTab.Recent) stringResource(R.string.home_no_recent) else stringResource(R.string.home_empty),
                emptyMessage = if (t == HomeTab.Recent) stringResource(R.string.home_subscribe) else stringResource(R.string.home_refresh),
                shelfShorts = t == HomeTab.ForYou,
            )
        }
    }
}

@Composable
private fun tabName(t: HomeTab): String = when (t) {
    HomeTab.ForYou -> stringResource(R.string.home_all)
    HomeTab.Recent -> stringResource(R.string.home_recent)
    is HomeTab.Topic -> stringResource(t.label)
    is HomeTab.Own -> t.name
}

/** The shared video grid of Home and its chips: pull to refresh, endless scroll, Shorts shelf. */
@Composable
fun FeedGrid(
    gridState: androidx.compose.foundation.lazy.grid.LazyGridState,
    state: ListState<ContentItem>,
    filter: ContentFilter?,
    progress: Map<String, Float>,
    padding: PaddingValues,
    onRefresh: () -> Unit,
    onMore: () -> Unit,
    onRetryMore: () -> Unit,
    emptyTitle: String,
    emptyMessage: String,
    shelfShorts: Boolean,
) {
    val settings = LocalSettings.current
    gridState.OnNearEnd { onMore() }
    // A refresh brings a new first page: start again from its top.
    val firstKey = state.items.firstOrNull()?.key?.toString()
    var seenFirst by rememberSaveable { androidx.compose.runtime.mutableStateOf(firstKey) }
    LaunchedEffect(firstKey) {
        if (firstKey != null && seenFirst != null && firstKey != seenFirst) gridState.scrollToItem(0)
        seenFirst = firstKey
    }
    val visible = remember(state.items, filter) { filter?.apply(state.items, allowShorts = true) ?: state.items }
    val shorts = remember(visible, settings.hideShorts) {
        if (settings.hideShorts) emptyList() else visible.filterIsInstance<VideoItem>().filter { it.isShort }
    }
    val regular = remember(visible) { visible.filter { !(it is VideoItem && it.isShort) } }
    val columns = if (settings.gridColumns > 0) GridCells.Fixed(settings.gridColumns) else GridCells.Adaptive(340.dp)

    com.streamtube.app.ui.components.RefreshBox(state.refreshing, onRefresh, padding.calculateTopPadding(), Modifier.fillMaxSize()) {
        when {
            state.loading && state.items.isEmpty() -> LazyVerticalGrid(columns, contentPadding = padding, userScrollEnabled = false) {
                items(6, span = { GridItemSpan(1) }) { VideoCardSkeleton() }
            }
            state.error != null && state.items.isEmpty() -> Box(Modifier.fillMaxSize().padding(padding), contentAlignment = Alignment.Center) {
                ErrorState(state.error, onRetry = onRefresh)
            }
            state.loaded && regular.isEmpty() && shorts.isEmpty() -> Box(Modifier.fillMaxSize().padding(padding), contentAlignment = Alignment.Center) {
                StateMessage(Lucide.Compass, emptyTitle, emptyMessage)
            }
            else -> LazyVerticalGrid(
                columns = columns,
                state = gridState,
                contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = padding.calculateBottomPadding() + 16.dp),
                modifier = Modifier.fillMaxSize(),
            ) {
                val head = if (shelfShorts && shorts.isNotEmpty()) regular.take(2) else regular
                videoItems(head, progress)
                if (shorts.isNotEmpty()) {
                    item(span = { GridItemSpan(maxLineSpan) }, key = "shorts-shelf") { ShortsShelf(shorts) }
                }
                if (shelfShorts && shorts.isNotEmpty()) videoItems(regular.drop(2), progress)
                if (state.loadingMore) item(span = { GridItemSpan(maxLineSpan) }) {
                    Box(Modifier.fillMaxWidth().padding(20.dp), contentAlignment = Alignment.Center) { CircularProgressIndicator(Modifier.width(28.dp)) }
                }
                if (state.moreError != null) item(span = { GridItemSpan(maxLineSpan) }) { ErrorState(state.moreError, onRetry = onRetryMore) }
            }
        }
    }
}

private fun LazyGridScope.videoItems(items: List<ContentItem>, progress: Map<String, Float>) {
    items(items.size, key = { items[it].key }, contentType = { items[it]::class }) { i ->
        when (val item = items[i]) {
            is VideoItem -> VideoCard(item, Modifier.animateItem(), progress = progress[item.id] ?: 0f)
            else -> ContentItemRow(item, progress)
        }
    }
}

@Composable
fun ShortsShelf(shorts: List<VideoItem>) {
    Column(Modifier.padding(bottom = 16.dp)) {
        ShortsShelfHeader()
        LazyRow(contentPadding = PaddingValues(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            items(shorts, key = { it.id }) { ShortCard(it, shorts, Modifier.width(168.dp)) }
        }
    }
}

