package com.streamtube.app.ui

import com.streamtube.app.i18n.tr
import androidx.compose.ui.res.stringResource
import com.streamtube.app.R
import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContentTransitionScope
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import com.streamtube.app.ui.components.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.graphics.graphicsLayer
import com.streamtube.app.ui.components.pressScale
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.toRoute
import com.streamtube.app.AppContainer
import com.streamtube.app.AppPanel
import com.streamtube.app.data.together.RoomEvent
import com.streamtube.app.ui.components.BellSheet
import com.streamtube.app.ui.components.RoomSheet
import com.streamtube.app.data.ResolvedLink
import com.streamtube.app.data.model.VideoItem
import com.streamtube.app.player.PlayerEvent
import com.streamtube.app.ui.components.DownloadDialog
import com.streamtube.app.ui.components.SaveToPlaylistSheet
import com.streamtube.app.ui.components.VideoMenuSheet
import com.streamtube.app.ui.icons.Lucide
import com.streamtube.app.ui.components.LocalBottomSpace
import com.streamtube.app.ui.components.pressable
import com.streamtube.app.ui.look.Iruka
import com.streamtube.app.ui.look.Kind
import com.streamtube.app.ui.look.LocalBackdrop
import com.streamtube.app.ui.look.LocalWater
import com.streamtube.app.ui.look.LocalUnder
import com.streamtube.app.data.update.UpdateWorker
import com.streamtube.app.ui.components.WhatsNewSheet
import com.streamtube.app.ui.look.LocalWindow
import com.streamtube.app.ui.look.behindGlass
import com.streamtube.app.ui.look.glass
import com.streamtube.app.ui.look.glider
import com.streamtube.app.ui.look.rememberBackdrop
import com.streamtube.app.ui.look.rememberGlider
import com.streamtube.app.ui.look.rememberWater
import com.streamtube.app.ui.look.water
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.ui.layout.onSizeChanged
import com.streamtube.app.ui.screens.channel.ChannelScreen
import com.streamtube.app.ui.screens.downloads.DownloadsScreen
import com.streamtube.app.ui.screens.home.HomeScreen
import com.streamtube.app.ui.screens.library.ChannelsScreen
import com.streamtube.app.ui.screens.library.HistoryScreen
import com.streamtube.app.ui.screens.library.LibraryScreen
import com.streamtube.app.ui.screens.library.LocalPlaylistScreen
import com.streamtube.app.ui.screens.playlist.PlaylistScreen
import com.streamtube.app.ui.screens.search.SearchScreen
import com.streamtube.app.ui.screens.settings.SettingsScreen
import com.streamtube.app.ui.screens.shorts.ShortsScreen
import com.streamtube.app.ui.screens.subscriptions.SubscriptionsScreen
import com.streamtube.app.ui.screens.watch.PlayerSheet
import com.streamtube.app.ui.screens.watch.PlayerSheetState
import com.streamtube.app.ui.screens.watch.VideoSurface
import com.streamtube.app.ui.theme.OverVideoTheme
import com.streamtube.app.ui.theme.StatusBarOverVideo
import com.streamtube.app.ui.theme.StreamTubeTheme
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch

/** What the activity does for the UI: fullscreen, picture-in-picture, the media session. */
interface ActivityHooks {
    val isInPictureInPicture: Boolean
    fun setFullscreen(on: Boolean, portraitVideo: Boolean)
    fun ensureMediaSession()
    fun setPipSourceRect(rect: android.graphics.Rect?) {}
    /** Emits when the device is turned upright during landscape fullscreen (#488). */
    val exitFullscreen: kotlinx.coroutines.flow.Flow<Unit> get() = kotlinx.coroutines.flow.emptyFlow()
}

private data class MenuTarget(val video: VideoItem, val playlistId: Long?, val fromHistory: Boolean)

data class ShortsSession(val list: List<VideoItem>, val start: Int)

private data class Tab(val route: Any, val label: Int, val icon: ImageVector)

@Composable
fun StreamTubeRoot(container: AppContainer, hooks: ActivityHooks, links: Flow<String>, openPlayer: Flow<Unit>, openDownloads: Flow<Unit>) {
    val settings by container.settings.settings.collectAsState()
    val filmColour by container.filmColour.colour.collectAsState()
    StreamTubeTheme(settings, filmColour) {
        val context = LocalContext.current
        val nav = rememberNavController()
        val screenWidth = LocalConfiguration.current.screenWidthDp
        val sheet = remember { PlayerSheetState(screenWidth) }
        val snackbar = remember { SnackbarHostState() }
        val scope = rememberCoroutineScope()
        var menuFor by remember { mutableStateOf<MenuTarget?>(null) }
        var saveFor by remember { mutableStateOf<VideoItem?>(null) }
        var downloadFor by remember { mutableStateOf<VideoItem?>(null) }
        var shortsSession by remember { mutableStateOf<ShortsSession?>(null) }
        val reselect = remember { kotlinx.coroutines.flow.MutableSharedFlow<Any>(extraBufferCapacity = 4) }
        var activeTab by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf<String?>(null) }
        val manager = container.player
        val playerState by manager.state.collectAsState()
        val updateState by container.updater.state.collectAsState()
        val showUpdateDialog by container.updater.showDialog.collectAsState()

        LaunchedEffect(Unit) {
            container.updater.cleanupDownloadedApks()
            if (settings.checkUpdates) {
                container.updater.checkForUpdate(manual = false)
            }
            container.news.openAfterUpdate()
        }
        val news by container.news.shown.collectAsState()
        LaunchedEffect(settings.checkUpdates) { runCatching { UpdateWorker.follow(context, settings.checkUpdates) } }

        val notificationPermission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { }

        val actions = remember(nav) {
            object : AppActions {
                override fun playVideo(video: VideoItem, queue: List<VideoItem>?, queueTitle: String?, startMs: Long?) {
                    manager.play(video, queue, queueTitle, startMs)
                    sheet.panel = null
                    scope.launch { sheet.expand() }
                }
                override fun playOffline(video: VideoItem, uri: android.net.Uri) {
                    manager.playOffline(video, uri)
                    sheet.panel = null
                    scope.launch { sheet.expand() }
                }
                override fun openShort(video: VideoItem, list: List<VideoItem>) {
                    val shorts = list.filter { it.isShort }.ifEmpty { listOf(video) }
                    shortsSession = ShortsSession(shorts, shorts.indexOfFirst { it.id == video.id }.coerceAtLeast(0))
                    collapsePlayer()
                    nav.navigate(ShortsViewerRoute)
                }
                override fun openChannel(url: String, name: String?) { collapsePlayer(); nav.navigate(ChannelRoute(url, name)) }
                override fun openPlaylist(url: String) { collapsePlayer(); nav.navigate(PlaylistRoute(url)) }
                override fun openLocalPlaylist(id: Long) { collapsePlayer(); nav.navigate(LocalPlaylistRoute(id)) }
                override fun openSearch(query: String?) { collapsePlayer(); nav.navigate(SearchRoute(query)) }
                override fun openSettings(category: String?) { collapsePlayer(); nav.navigate(SettingsRoute(category)) }
                override fun openHistory() { nav.navigate(HistoryRoute) }
                override fun openAccount() { collapsePlayer(); nav.navigate(AccountRoute) { launchSingleTop = true } }
                override fun openDownloads() { collapsePlayer(); nav.navigate(DownloadsRoute) }
                override fun openBell() { container.panel.value = AppPanel.Bell }
                override fun openRoom() { container.panel.value = AppPanel.Room }
                override fun openSubscriptionsManager() { nav.navigate(ChannelsRoute) }
                override fun showVideoMenu(video: VideoItem, playlistId: Long?, fromHistory: Boolean) { menuFor = MenuTarget(video, playlistId, fromHistory) }
                override fun share(title: String, url: String) {
                    val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, url).putExtra(Intent.EXTRA_SUBJECT, title)
                    context.startActivity(Intent.createChooser(send, tr("Share")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                }
                override fun openUrl(url: String) {
                    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, android.net.Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                }
                override fun toast(message: String, actionLabel: String?, action: (() -> Unit)?) {
                    scope.launch {
                        snackbar.currentSnackbarData?.dismiss()
                        val r = snackbar.showSnackbar(message, actionLabel, duration = SnackbarDuration.Short)
                        if (r == SnackbarResult.ActionPerformed) action?.invoke()
                    }
                }
                override fun back() { nav.popBackStack() }
                override fun handleLink(url: String): Boolean {
                    if (!Regex("(youtube\\.com|youtu\\.be|youtube-nocookie\\.com)", RegexOption.IGNORE_CASE).containsMatchIn(url)) return false
                    scope.launch {
                        when (val r = container.youtube.resolveLink(url)) {
                            is ResolvedLink.Video -> playVideo(VideoItem(r.id, ""), startMs = r.startSec * 1000)
                            is ResolvedLink.Channel -> openChannel(r.url)
                            is ResolvedLink.Playlist -> openPlaylist(r.url)
                            null -> openUrl(url)
                        }
                    }
                    return true
                }
                private fun collapsePlayer() {
                    if (sheet.progress.value > 0.5f && manager.state.value.current != null) scope.launch { sheet.collapse() }
                }
            }
        }

        LaunchedEffect(Unit) { links.collect { if (!actions.handleLink(it)) actions.openSearch(it) } }
        LaunchedEffect(Unit) { openPlayer.collect { if (manager.state.value.current != null) sheet.expand() } }
        LaunchedEffect(Unit) { openDownloads.collect { actions.openDownloads() } }
        LaunchedEffect(Unit) { container.accountSync.results.collect { actions.toast(it.summary()) } }
        LaunchedEffect(Unit) {
            manager.events.collect { e ->
                when (e) {
                    is PlayerEvent.Skipped -> actions.toast(tr("Skipped {0}", tr(e.segment.category.label).lowercase()), tr("Undo")) { manager.undoSkip(e) }
                    is PlayerEvent.Message -> actions.toast(e.text)
                }
            }
        }
        LaunchedEffect(Unit) {
            container.together.events.collect { e ->
                when (e) {
                    is RoomEvent.Message -> actions.toast(e.text)
                    is RoomEvent.Knock -> launch {
                        snackbar.currentSnackbarData?.dismiss()
                        val r = snackbar.showSnackbar(tr("{0} wants to watch with you", e.person.name), tr("Let in"), duration = SnackbarDuration.Long)
                        if (r == SnackbarResult.ActionPerformed) container.together.admit(e.person.id)
                    }
                    RoomEvent.Opened -> { sheet.panel = null; launch { sheet.expand() } }
                }
            }
        }
        val hasPlayer = playerState.current != null
        LaunchedEffect(hasPlayer) {
            if (hasPlayer) {
                hooks.ensureMediaSession()
                if (Build.VERSION.SDK_INT >= 33 && ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                    notificationPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
                }
            } else {
                sheet.fullscreen = false
                sheet.progress.snapTo(1f)
            }
        }
        // Fullscreen follows the sheet; rotating to landscape opens it (Settings › Player).
        val portraitVideo = playerState.aspectRatio < 0.95f
        LaunchedEffect(sheet.fullscreen, portraitVideo) { hooks.setFullscreen(sheet.fullscreen, portraitVideo) }
        val orientation = LocalConfiguration.current.orientation
        var autoFullscreen by remember { mutableStateOf(false) }
        LaunchedEffect(Unit) { hooks.exitFullscreen.collect { if (sheet.fullscreen) { sheet.fullscreen = false; autoFullscreen = false } } }
        LaunchedEffect(orientation) {
            if (orientation == Configuration.ORIENTATION_LANDSCAPE && hasPlayer && sheet.progress.value > 0.5f && settings.rotateToFullscreen && !sheet.fullscreen) {
                sheet.fullscreen = true; autoFullscreen = true
            } else if (orientation == Configuration.ORIENTATION_PORTRAIT && sheet.fullscreen && autoFullscreen && !portraitVideo) {
                sheet.fullscreen = false; autoFullscreen = false
            }
        }

        CompositionLocalProvider(LocalContainer provides container, LocalSettings provides settings, LocalActions provides actions, LocalTabReselect provides reselect) {
            if (hooks.isInPictureInPicture && hasPlayer) {
                Box(Modifier.fillMaxSize().background(Color.Black)) {
                    VideoSurface(manager.player, Modifier.fillMaxSize(), captionScale = settings.captionScale * 0.8f, captionBackground = settings.captionBackground, caption = manager.caption.collectAsState().value)
                }
                return@CompositionLocalProvider
            }
            val backStack by nav.currentBackStackEntryAsState()
            val dest = backStack?.destination
            val showBottomBar = dest != null && !(dest.hasRoute<SearchRoute>() || dest.hasRoute<SettingsRoute>() || dest.hasRoute<ShortsViewerRoute>() || (settings.shortsFullscreen && dest.hasRoute<ShortsRoute>()) || dest.hasRoute<WebSignInRoute>() || dest.hasRoute<AccountRoute>())
            val navInset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
            // The bar floats: a gap below it, and one between it and what stops above it.
            val barGap = if (navInset > 0.dp) 4.dp else 10.dp
            val barHeight = if (showBottomBar) BAR_HEIGHT + barGap + 8.dp + navInset else navInset + barGap
            val p = if (hasPlayer) sheet.progress.value else 0f
            // Shorts is dark with its bottom bar in either theme, and the open player has black behind the status bar.
            val inShorts = dest != null && (dest.hasRoute<ShortsRoute>() || dest.hasRoute<ShortsViewerRoute>())
            val playerOpen by remember { androidx.compose.runtime.derivedStateOf { sheet.progress.value > 0.5f } }
            StatusBarOverVideo(settings, overVideo = (inShorts && !playerOpen) || (hasPlayer && sheet.fullscreen), navBarToo = inShorts && !(hasPlayer && playerOpen))
            // Shorts has no mini player over it, as on YouTube. It's back on the next page.
            val minimized by remember { androidx.compose.runtime.derivedStateOf { sheet.progress.targetValue < 0.5f && sheet.progress.value < 0.02f } }
            val showPlayer = hasPlayer && !(inShorts && minimized)
            // The floating mini player sits over the page, as on YouTube; the docked bar takes its own row.
            val miniSpace = if (showPlayer && !sheet.fullscreen && settings.miniPlayerStyle != "youtube") 72.dp else 0.dp

            val tabs = buildList {
                add(Tab(HomeRoute, R.string.nav_home, Lucide.House))
                if (!settings.hideShortsNavButton) add(Tab(ShortsRoute, R.string.nav_shorts, Lucide.Zap))
                add(Tab(SubscriptionsRoute, R.string.nav_subs, Lucide.Tv))
                add(Tab(LibraryRoute, R.string.nav_you, Lucide.CircleUser))
            }
            val start: Any = remember {
                when (settings.startPage) {
                    "shorts" -> ShortsRoute
                    "subscriptions" -> SubscriptionsRoute
                    "library" -> LibraryRoute
                    else -> HomeRoute
                }
            }

            // The tab whose pages are showing: the last tab root on the way to the current page.
            LaunchedEffect(dest) {
                val d = dest ?: return@LaunchedEffect
                tabs.firstOrNull { d.hasRoute(it.route::class) }?.let { activeTab = it.route::class.qualifiedName }
            }
            val currentTab = activeTab ?: start::class.qualifiedName

            val pal = Iruka.pal
            val water = rememberWater(pal, Iruka.look)
            val backdrop = rememberBackdrop()
            var window by remember { mutableStateOf(androidx.compose.ui.unit.IntSize.Zero) }
            CompositionLocalProvider(LocalWater provides water, LocalWindow provides window, LocalUnder provides backdrop) {
            Box(Modifier.fillMaxSize().onSizeChanged { window = it }.water(water)) {
                // Shorts fill the space over the bar; every other page passes below it.
                CompositionLocalProvider(LocalBottomSpace provides if (inShorts) 0.dp else barHeight + miniSpace) { NavHost(
                    navController = nav,
                    startDestination = start,
                    modifier = Modifier.fillMaxSize().then(if (inShorts) Modifier.background(Color.Black).padding(bottom = barHeight) else Modifier).behindGlass(backdrop),
                    enterTransition = { pushEnter() },
                    exitTransition = { pushExit() },
                    popEnterTransition = { popEnter() },
                    popExitTransition = { popExit() },
                ) {
                    composable<HomeRoute>(enterTransition = { tabEnter() }, exitTransition = { tabExit() }, popEnterTransition = { tabEnter() }, popExitTransition = { tabExit() }) { HomeScreen() }
                    composable<ShortsRoute>(enterTransition = { tabEnter() }, exitTransition = { tabExit() }, popEnterTransition = { tabEnter() }, popExitTransition = { tabExit() }) { ShortsScreen(session = null) }
                    composable<SubscriptionsRoute>(enterTransition = { tabEnter() }, exitTransition = { tabExit() }, popEnterTransition = { tabEnter() }, popExitTransition = { tabExit() }) { SubscriptionsScreen() }
                    composable<LibraryRoute>(enterTransition = { tabEnter() }, exitTransition = { tabExit() }, popEnterTransition = { tabEnter() }, popExitTransition = { tabExit() }) { LibraryScreen() }
                    composable<SearchRoute> { SearchScreen(it.toRoute<SearchRoute>().query) }
                    composable<ChannelRoute> { val r = it.toRoute<ChannelRoute>(); ChannelScreen(r.url, r.name) }
                    composable<PlaylistRoute> { PlaylistScreen(it.toRoute<PlaylistRoute>().url) }
                    composable<LocalPlaylistRoute> { LocalPlaylistScreen(it.toRoute<LocalPlaylistRoute>().id) }
                    composable<HistoryRoute> { HistoryScreen() }
                    composable<DownloadsRoute> { DownloadsScreen() }
                    composable<ChannelsRoute> { ChannelsScreen() }
                    composable<SettingsRoute> { SettingsScreen(it.toRoute<SettingsRoute>().category) }
                    composable<ShortsViewerRoute> { ShortsScreen(session = shortsSession) }
                    composable<AccountRoute> { com.streamtube.app.ui.screens.account.AccountScreen(onWebSignIn = { nav.navigate(WebSignInRoute) }) }
                    composable<WebSignInRoute>(enterTransition = { slideInVertically(tween(DURATION)) { it / 6 } + fadeIn(tween(DURATION)) }, popExitTransition = { slideOutVertically(tween(DURATION)) { it / 6 } + fadeOut(tween(DURATION / 2)) }) {
                        com.streamtube.app.ui.screens.account.WebSignInScreen { message ->
                            nav.popBackStack()
                            message?.let { actions.toast(it) }
                        }
                    }
                } }

                // Bottom navigation slides away as the player opens.
                if (showBottomBar && !sheet.fullscreen) OverVideoTheme(settings, active = inShorts) {
                    val glider = rememberGlider()
                    CompositionLocalProvider(LocalBackdrop provides backdrop) {
                        Row(
                            Modifier.align(Alignment.BottomCenter).offset(y = barHeight * p)
                                .padding(start = 14.dp, end = 14.dp, bottom = navInset + barGap).widthIn(max = 480.dp).fillMaxWidth().height(BAR_HEIGHT)
                                .glass(if (inShorts) Kind.Film else Kind.Bar, BAR_HEIGHT / 2).padding(5.dp)
                                .glider(glider, Iruka.pal.accent.copy(alpha = if (Iruka.pal.dark) 0.22f else 0.16f), BAR_HEIGHT / 2 - 5.dp),
                        ) {
                            tabs.forEach { t ->
                                val name = t.route::class.qualifiedName
                                val selected = currentTab == name
                                BottomItem(t, selected, settings.showNavLabels, with(glider) { Modifier.weight(1f).mark(selected) }) {
                                    val onRoot = dest?.hasRoute(t.route::class) == true
                                    when {
                                        // Already on the tab's main page: scroll it to the top (or refresh), like YouTube.
                                        onRoot -> reselect.tryEmit(t.route)
                                        // Deeper inside the same tab: back to its main page.
                                        selected -> {
                                            if (!nav.popBackStack(t.route, inclusive = false)) {
                                                nav.navigate(t.route) {
                                                    popUpTo(nav.graph.findStartDestination().id)
                                                    launchSingleTop = true
                                                }
                                            }
                                        }
                                        else -> {
                                            activeTab = name
                                            nav.navigate(t.route) {
                                                popUpTo(nav.graph.findStartDestination().id) { saveState = true }
                                                launchSingleTop = true
                                                restoreState = true
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                if (showPlayer) {
                    CompositionLocalProvider(LocalBackdrop provides backdrop) { PlayerSheet(
                        manager, sheet, bottomBarHeight = barHeight,
                        onDownload = { playerState.current?.let { downloadFor = it } },
                        onSave = { playerState.current?.let { saveFor = it } },
                        onClosed = { hooks.setPipSourceRect(null) },
                        onPipRectChanged = { rect -> hooks.setPipSourceRect(rect) },
                    ) }
                }

                SnackbarHost(
                    snackbar,
                    Modifier.align(Alignment.BottomCenter).padding(bottom = if (p > 0.5f) navInset + 8.dp else barHeight + miniSpace + 8.dp),
                ) { data ->
                    CompositionLocalProvider(LocalBackdrop provides backdrop.takeIf { p < 0.5f }) {
                        Row(
                            Modifier.padding(horizontal = 16.dp).glass(Kind.Panel, 22.dp).padding(start = 18.dp, end = 8.dp).heightIn(min = 44.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(data.visuals.message, Modifier.weight(1f, fill = false).padding(vertical = 10.dp), style = MaterialTheme.typography.bodyMedium, color = pal.text, maxLines = 2, overflow = TextOverflow.Ellipsis)
                            val label = data.visuals.actionLabel
                            if (label != null) TextButton(onClick = { data.performAction() }) { Text(label, color = pal.accent) } else Spacer(Modifier.size(10.dp))
                        }
                    }
                }
            }
            }

            // These lie over the open player as often as over a page: their glass blurs whichever it is.
            CompositionLocalProvider(LocalWater provides water, LocalWindow provides window, LocalUnder provides (sheet.under.takeIf { p > 0.5f } ?: backdrop)) {
            menuFor?.let { (v, pid, fromHistory) ->
                VideoMenuSheet(v, pid, fromHistory = fromHistory, onDismiss = { menuFor = null }, onSave = { saveFor = v }, onDownload = { downloadFor = v })
            }
            saveFor?.let { v -> SaveToPlaylistSheet(v) { saveFor = null } }
            downloadFor?.let { v -> DownloadDialog(v) { downloadFor = null } }

            val panel by container.panel.collectAsState()
            when (panel) {
                AppPanel.Bell -> BellSheet { container.panel.value = null }
                AppPanel.Room -> RoomSheet { container.panel.value = null }
                null -> Unit
            }

            if (news > 0) WhatsNewSheet(container.news.versions, news, container.news.before, onAll = { container.news.open(Int.MAX_VALUE) }, onDismiss = { container.news.close() })
            else if (showUpdateDialog) {
                AppUpdateDialog(
                    state = updateState,
                    deleteAfterInstall = settings.deleteApkAfterInstall,
                    onToggleDeleteAfterInstall = { v ->
                        scope.launch { container.settings.set(com.streamtube.app.data.prefs.K.deleteApkAfterInstall, v) }
                    },
                    onUpdate = { rel -> container.updater.downloadAndInstall(rel) },
                    onInstall = { file -> container.updater.launchInstaller(file) },
                    onDismiss = { container.updater.dismissDialog() },
                )
            }
            }
        }
    }
}

@Composable
private fun AppUpdateDialog(
    state: com.streamtube.app.data.update.UpdateState,
    deleteAfterInstall: Boolean,
    onToggleDeleteAfterInstall: (Boolean) -> Unit,
    onUpdate: (com.streamtube.app.data.update.AppRelease) -> Unit,
    onInstall: (java.io.File) -> Unit,
    onDismiss: () -> Unit,
) {
    val (title, release) = when (state) {
        is com.streamtube.app.data.update.UpdateState.Available -> tr("New update available") to state.release
        is com.streamtube.app.data.update.UpdateState.Downloading -> tr("Downloading update") to state.release
        is com.streamtube.app.data.update.UpdateState.ReadyToInstall -> tr("Ready to install") to state.release
        is com.streamtube.app.data.update.UpdateState.Error -> tr("Update failed") to state.release
        else -> return
    }
    com.streamtube.app.ui.components.AlertDialog(
        onDismissRequest = { if (state !is com.streamtube.app.data.update.UpdateState.Downloading) onDismiss() },
        title = { Text(title) },
        text = {
            Column {
                if (release != null) {
                    Text(tr("Iruka {0} is available.", release.version), style = MaterialTheme.typography.bodyMedium)
                    if (release.news.isNotEmpty()) {
                        if (release.news.size > 1) Text(tr("Everything new since Iruka {0}", com.streamtube.app.BuildConfig.VERSION_NAME.removeSuffix("-debug")), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        Spacer(Modifier.height(14.dp))
                        com.streamtube.app.ui.components.NewsList(release.news)
                    } else if (release.notes.isNotBlank()) {
                        Spacer(Modifier.height(8.dp))
                        Text(
                            com.streamtube.app.data.update.AppUpdater.plainNotes(release.notes),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 8,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                if (state is com.streamtube.app.data.update.UpdateState.Downloading) {
                    Spacer(Modifier.height(12.dp))
                    androidx.compose.material3.LinearProgressIndicator(
                        progress = { state.progress },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(tr("{0}%", (state.progress * 100).toInt()), style = MaterialTheme.typography.labelSmall)
                }
                if (state is com.streamtube.app.data.update.UpdateState.Error) {
                    Spacer(Modifier.height(8.dp))
                    Text(state.message, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
                }
                Spacer(Modifier.height(8.dp))
                Row(
                    Modifier.fillMaxWidth().clickable { onToggleDeleteAfterInstall(!deleteAfterInstall) }.padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    androidx.compose.material3.Checkbox(checked = deleteAfterInstall, onCheckedChange = onToggleDeleteAfterInstall)
                    Spacer(Modifier.size(6.dp))
                    Text(tr("Delete APK after installation"), style = MaterialTheme.typography.bodySmall)
                }
            }
        },
        confirmButton = {
            when (state) {
                is com.streamtube.app.data.update.UpdateState.Available ->
                    TextButton(onClick = { onUpdate(state.release) }) { Text(tr("Update")) }
                is com.streamtube.app.data.update.UpdateState.ReadyToInstall ->
                    TextButton(onClick = { onInstall(state.file) }) { Text(tr("Install")) }
                is com.streamtube.app.data.update.UpdateState.Error ->
                    state.release?.let { rel -> TextButton(onClick = { onUpdate(rel) }) { Text(tr("Retry")) } }
                else -> {}
            }
        },
        dismissButton = {
            if (state !is com.streamtube.app.data.update.UpdateState.Downloading) {
                TextButton(onClick = onDismiss) { Text(tr("Update later")) }
            }
        },
    )
}

private val BAR_HEIGHT = 60.dp

@Composable
private fun BottomItem(tab: Tab, selected: Boolean, showLabel: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val pal = Iruka.pal
    // Becoming the chosen tab gives the icon a small pop as the highlight arrives.
    val pop = remember { androidx.compose.animation.core.Animatable(1f) }
    var first by remember { mutableStateOf(true) }
    val look = Iruka.look
    LaunchedEffect(selected) {
        if (selected && !first && look.moves) {
            pop.snapTo(0.8f)
            pop.animateTo(1f, look.spring(420f, 0.45f))
        }
        first = false
    }
    val ink by androidx.compose.animation.animateColorAsState(if (selected) pal.accent else pal.text, label = "navInk")
    Column(
        modifier.fillMaxSize().pressable(onClick = onClick, sink = 0.9f, highlight = false, role = androidx.compose.ui.semantics.Role.Tab),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = androidx.compose.foundation.layout.Arrangement.Center,
    ) {
        Icon(tab.icon, stringResource(tab.label), Modifier.graphicsLayer { scaleX = pop.value; scaleY = pop.value }.size(if (showLabel) 21.dp else 24.dp), tint = ink)
        if (showLabel) Text(stringResource(tab.label), Modifier.padding(top = 2.dp), color = if (selected) pal.accent else pal.text2, fontSize = 10.sp, lineHeight = 13.sp, style = MaterialTheme.typography.labelSmall, maxLines = 1)
    }
}

// Material motion: fade through between tabs, shared X axis for pushed pages.
private const val DURATION = 220
private fun AnimatedContentTransitionScope<NavBackStackEntry>.tabEnter(): EnterTransition =
    fadeIn(tween(DURATION - 70, delayMillis = 70)) + scaleIn(tween(DURATION - 70, delayMillis = 70), initialScale = 0.96f)
private fun AnimatedContentTransitionScope<NavBackStackEntry>.tabExit(): ExitTransition = fadeOut(tween(90))
private fun AnimatedContentTransitionScope<NavBackStackEntry>.pushEnter(): EnterTransition =
    slideInHorizontally(tween(DURATION, easing = FastOutSlowInEasing)) { it / 8 } + fadeIn(tween(DURATION))
private fun AnimatedContentTransitionScope<NavBackStackEntry>.pushExit(): ExitTransition =
    slideOutHorizontally(tween(DURATION, easing = FastOutSlowInEasing)) { -it / 8 } + fadeOut(tween(DURATION / 2))
private fun AnimatedContentTransitionScope<NavBackStackEntry>.popEnter(): EnterTransition =
    slideInHorizontally(tween(DURATION, easing = FastOutSlowInEasing)) { -it / 8 } + fadeIn(tween(DURATION))
private fun AnimatedContentTransitionScope<NavBackStackEntry>.popExit(): ExitTransition =
    slideOutHorizontally(tween(DURATION, easing = FastOutSlowInEasing)) { it / 8 } + fadeOut(tween(DURATION / 2))
