package com.streamtube.app.ui.screens.watch

import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.components.pressable
import com.streamtube.app.ui.icons.Lucide
import com.streamtube.app.ui.look.Iruka
import com.streamtube.app.ui.look.Kind
import com.streamtube.app.ui.look.glass
import androidx.compose.animation.EnterTransition
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Brush
import android.app.Activity
import android.content.Context
import android.media.AudioManager
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import com.streamtube.app.ui.components.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import com.streamtube.app.ui.components.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import com.streamtube.app.ui.components.pressScale
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.streamtube.app.player.PlayerManager
import com.streamtube.app.player.PlayerState
import com.streamtube.app.ui.LocalSettings
import com.streamtube.app.util.Format
import com.streamtube.app.util.speed
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

private enum class SeekSide { Back, Forward }

/** The see-through dark circle behind each control, as in YouTube's 2025 player. */
private val ControlBg = Color.Black.copy(alpha = 0.4f)

/**
 * Everything drawn over the video: the controls shade, double-tap seeking, hold for 2x,
 * fullscreen swipe controls, the seek bar with previews, and SponsorBlock's skip button.
 */
@Composable
fun PlayerControls(
    manager: PlayerManager,
    state: PlayerState,
    fullscreen: Boolean,
    onToggleFullscreen: () -> Unit,
    onCollapse: () -> Unit,
    onOpenSettings: () -> Unit,
    onOpenChapters: () -> Unit,
    modifier: Modifier = Modifier,
    ui: PlayerUi = remember { PlayerUi() },
    /** Like, dislike, comments, save and share, under the seek bar in fullscreen (as on YouTube). */
    fullscreenActions: (@Composable () -> Unit)? = null,
    /** Fullscreen: swiping up on the video shows More videos. */
    onSwipeUp: () -> Unit = {},
    /** Fullscreen: swiping down closes More videos, else leaves fullscreen (when that setting is on). */
    onSwipeDown: () -> Unit = {},
    /** Fullscreen: a vertical swipe in progress, as a share of the height (down > 0). */
    onSwipeDrag: (Float) -> Unit = {},
    /** Fullscreen: the swipe ended, whatever it did. */
    onSwipeRelease: () -> Unit = {},
    /** Fullscreen: tapping the title opens the description beside the video, as on YouTube. */
    onTitleClick: () -> Unit = {},
) {
    val appActions = com.streamtube.app.ui.LocalActions.current
    val container = com.streamtube.app.ui.LocalContainer.current
    val uiScope = rememberCoroutineScope()
    val settings = LocalSettings.current
    val progress by manager.progress.collectAsState()
    val context = LocalContext.current
    var visible by ui::visible
    var interaction by ui::interaction
    var scrubMs by ui::scrubMs
    var seekSide by remember { mutableStateOf<SeekSide?>(null) }
    var seekAmount by remember { mutableIntStateOf(0) }
    var seekTick by remember { mutableIntStateOf(0) }
    var holding by remember { mutableStateOf(false) }
    val latestHaptics = androidx.compose.ui.platform.LocalHapticFeedback.current
    var swipe by remember { mutableStateOf<Pair<ImageVector, Float>?>(null) }
    val step = settings.doubleTapSeekSec
    // The drop keeps its number while it goes away.
    val shownSeek = remember { intArrayOf(0) }.also { if (seekAmount > 0) it[0] = seekAmount }[0]

    // Auto-hide while playing.
    LaunchedEffect(visible, interaction, state.isPlaying, scrubMs) {
        if (visible && state.isPlaying && scrubMs == null) {
            delay(settings.controlsTimeoutSec * 1000L)
            visible = false
        }
    }
    LaunchedEffect(seekTick) {
        if (seekSide != null) {
            delay(800)
            seekSide = null
            seekAmount = 0
        }
    }
    val latestState by rememberUpdatedState(state)
    val latestSettings by rememberUpdatedState(settings)
    val latestStep by rememberUpdatedState(step)
    val tapScope = rememberCoroutineScope()
    val latestSwipeUp by rememberUpdatedState(onSwipeUp)
    val latestSwipeDown by rememberUpdatedState(onSwipeDown)
    val latestSwipeDrag by rememberUpdatedState(onSwipeDrag)
    val latestSwipeRelease by rememberUpdatedState(onSwipeRelease)

    BoxWithConstraints(modifier.fillMaxSize()) {
        // Gesture layer.
        Box(
            Modifier.fillMaxSize()
                .pointerInput(Unit) {
                    // YouTube's taps: one tap shows or hides the controls; a double tap on the left or
                    // right seeks; while that seek is showing, each further tap on the same side seeks
                    // again at once. Sides come from the player's size now, never a stale one.
                    var lastUpAt = 0L
                    var lastUpPos = Offset.Zero
                    var pendingTap: kotlinx.coroutines.Job? = null
                    val slop = 48.dp.toPx()
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        val up = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) { waitForUpOrCancellation() }
                        if (up == null) {
                            // Held (or dragged away): hold for 2x while it stays down.
                            val s = latestSettings
                            val pressed = currentEvent.changes.any { it.pressed }
                            if (pressed && s.holdForSpeed && latestState.isPlaying && latestState.current?.isLive != true &&
                                currentEvent.changes.none { it.isConsumed }) {
                                pendingTap?.cancel()
                                latestHaptics.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.LongPress)
                                holding = true
                                manager.holdSpeed(s.holdSpeed)
                                visible = false
                                waitForUpOrCancellation()
                                holding = false
                                manager.holdSpeed(null)
                            }
                            return@awaitEachGesture
                        }
                        val w = size.width.toFloat()
                        val x = up.position.x
                        val side = when {
                            x < w * 0.4f -> SeekSide.Back
                            x > w * 0.6f -> SeekSide.Forward
                            else -> null
                        }
                        val stepMs = latestStep * 1000L
                        val now = up.uptimeMillis
                        val quick = now - lastUpAt < viewConfiguration.doubleTapTimeoutMillis + 100 && (up.position - lastUpPos).getDistance() < slop * 3
                        val active = seekSide
                        when {
                            active != null && side == active -> {
                                pendingTap?.cancel()
                                manager.seekBy(if (side == SeekSide.Back) -stepMs else stepMs)
                                seekAmount += latestStep; seekTick++
                            }
                            quick && pendingTap?.isActive == true -> {
                                pendingTap?.cancel()
                                if (side != null) {
                                    manager.seekBy(if (side == SeekSide.Back) -stepMs else stepMs)
                                    seekSide = side; seekAmount = latestStep; seekTick++
                                    visible = false
                                } else {
                                    manager.togglePlay(); visible = true; interaction++
                                }
                            }
                            else -> {
                                seekSide = null
                                pendingTap = tapScope.launch {
                                    delay(viewConfiguration.doubleTapTimeoutMillis)
                                    visible = !visible; interaction++
                                }
                            }
                        }
                        lastUpAt = now
                        lastUpPos = up.position
                    }
                }
                .then(
                    if (fullscreen) Modifier.pointerInput(settings.swipeBrightness, settings.swipeVolume, settings.swipeToDismissFullscreen) {
                        var mode = 0 // 1 brightness, 2 volume, 3 dismiss / more videos
                        var startY = 0f
                        var value = 0f
                        val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
                        val maxVol = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC).toFloat()
                        detectVerticalDragGestures(
                            onDragStart = { o ->
                                val w = size.width.toFloat()
                                val h = size.height.toFloat()
                                startY = o.y
                                mode = when {
                                    o.y > h * 0.72f -> 3
                                    o.x < w * 0.28f && settings.swipeBrightness -> 1
                                    o.x > w * 0.72f && settings.swipeVolume -> 2
                                    else -> 3
                                }
                                value = when (mode) {
                                    1 -> currentBrightness(context)
                                    2 -> audio.getStreamVolume(AudioManager.STREAM_MUSIC) / maxVol
                                    else -> 0f
                                }
                            },
                            onDragEnd = {
                                if (mode == 3) {
                                    if (value < -0.06f) latestSwipeUp()
                                    else if (value > 0.10f) latestSwipeDown()
                                    latestSwipeRelease()
                                }
                                swipe = null; mode = 0
                            },
                            onDragCancel = { if (mode == 3) latestSwipeRelease(); swipe = null; mode = 0 },
                            onVerticalDrag = { change, dy ->
                                change.consume()
                                val h = size.height.toFloat().coerceAtLeast(1f)
                                when (mode) {
                                    1 -> {
                                        value = (value - dy / (h * 0.8f)).coerceIn(0.01f, 1f)
                                        setBrightness(context, value)
                                        swipe = Lucide.SunMedium to value
                                    }
                                    2 -> {
                                        value = (value - dy / (h * 0.8f)).coerceIn(0f, 1f)
                                        audio.setStreamVolume(AudioManager.STREAM_MUSIC, (value * maxVol).roundToInt(), 0)
                                        swipe = Lucide.Volume2 to value
                                    }
                                    3 -> { value += dy / h; latestSwipeDrag(value) }
                                }
                            },
                        )
                    } else Modifier
                )
        )

        // Double-tap seek feedback: a drop falls where the finger did.
        val splash = (maxWidth * 0.2f).coerceAtLeast(64.dp)
        AnimatedVisibility(seekSide == SeekSide.Back, Modifier.align(Alignment.CenterStart).width(splash * 2), enter = EnterTransition.None, exit = fadeOut(tween(200))) {
            Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { SeekSplash(shownSeek, forward = false, beat = seekTick) }
        }
        AnimatedVisibility(seekSide == SeekSide.Forward, Modifier.align(Alignment.CenterEnd).width(splash * 2), enter = EnterTransition.None, exit = fadeOut(tween(200))) {
            Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { SeekSplash(shownSeek, forward = true, beat = seekTick) }
        }

        // Hold-for-speed pill.
        AnimatedVisibility(holding, Modifier.align(Alignment.TopCenter).padding(top = 14.dp), enter = fadeIn() + scaleIn(initialScale = 0.8f), exit = fadeOut()) {
            Pill { Text(Format.speed(settings.holdSpeed), color = Color.White, fontWeight = FontWeight.SemiBold, fontSize = 14.sp); Icon(Lucide.FastForward, null, tint = Color.White, modifier = Modifier.size(18.dp)) }
        }

        // Brightness / volume indicator.
        swipe?.let { (icon, v) ->
            Box(Modifier.align(Alignment.TopCenter).padding(top = 24.dp)) {
                Pill {
                    Icon(icon, null, tint = Color.White, modifier = Modifier.size(20.dp))
                    Spacer(Modifier.width(10.dp))
                    Box(Modifier.width(120.dp).height(4.dp).clip(CircleShape).background(Color.White.copy(alpha = 0.28f))) {
                        Box(Modifier.fillMaxHeight().fillMaxWidth(v.coerceIn(0f, 1f)).background(Iruka.pal.accent))
                    }
                }
            }
        }

        val live = state.current?.isLive == true
        if (!fullscreen) {
            // The controls are under the film. A tap brings up two buttons and nothing else.
            AnimatedVisibility(visible && !holding, Modifier.align(Alignment.TopStart).padding(8.dp), enter = fadeIn(tween(150)), exit = fadeOut(tween(200))) {
                FilmButton(Lucide.ChevronDown, tr("Minimize"), 40.dp, onClick = onCollapse)
            }
            AnimatedVisibility(visible && !holding && seekSide == null, Modifier.align(Alignment.Center), enter = fadeIn(tween(150)) + scaleIn(initialScale = 0.8f), exit = fadeOut(tween(200))) {
                Box(Modifier.size(60.dp).glass(Kind.Film, shadow = 0.dp)) { PlayButton(manager, state, 60.dp, 28.dp, Color.White) { interaction++ } }
            }
        } else AnimatedVisibility(
            visible = visible || scrubMs != null,
            enter = fadeIn(tween(150)), exit = fadeOut(tween(200)), modifier = Modifier.fillMaxSize(),
        ) {
            Box(Modifier.fillMaxSize().drawBehind {
                // only the edges are shaded, for the words that lie on the picture itself
                drawRect(Brush.verticalGradient(0f to Color.Black.copy(alpha = 0.5f), 0.26f to Color.Transparent, 0.6f to Color.Transparent, 1f to Color.Black.copy(alpha = 0.6f)))
            }.displayCutoutPadding().navigationBarsPadding()) {
                Row(Modifier.fillMaxWidth().align(Alignment.TopStart).padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    FilmButton(Lucide.ChevronDown, tr("Minimize"), 42.dp, onClick = onToggleFullscreen)
                    if (settings.showTitleInPlayer) {
                        Column(Modifier.weight(1f).padding(horizontal = 8.dp).pressable(onClick = { interaction++; onTitleClick() }, corner = 10.dp).padding(horizontal = 6.dp, vertical = 2.dp)) {
                            Text(state.current?.title.orEmpty(), color = Color.White, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(state.current?.channelName.orEmpty(), color = Color.White.copy(alpha = 0.75f), style = MaterialTheme.typography.bodySmall, maxLines = 1)
                        }
                    } else Spacer(Modifier.weight(1f))
                }
                Column(Modifier.align(Alignment.BottomStart).fillMaxWidth().padding(horizontal = 14.dp).padding(bottom = 8.dp)) {
                    if (fullscreenActions != null) Box(Modifier.padding(bottom = 6.dp)) { fullscreenActions() }
                    // One bar of glass: play, time, the water, and the rest.
                    Row(Modifier.fillMaxWidth().height(52.dp).glass(Kind.Film, 26.dp, shadow = 0.dp).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        if (state.hasPrevious) IconButton(onClick = { manager.previous(); interaction++ }, modifier = Modifier.width(40.dp)) { Icon(Lucide.SkipBack, tr("Previous"), Modifier.size(20.dp), tint = Color.White) }
                        PlayButton(manager, state, 44.dp, 23.dp, Color.White) { interaction++ }
                        if (state.hasNext) IconButton(onClick = { manager.next(); interaction++ }, modifier = Modifier.width(40.dp)) { Icon(Lucide.SkipForward, tr("Next"), Modifier.size(20.dp), tint = Color.White) }
                        Spacer(Modifier.width(8.dp))
                        if (live) { LiveBadge(); Spacer(Modifier.weight(1f)) } else {
                            Text(Format.position(scrubMs ?: progress.positionMs), color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1)
                            SeaBar(
                                progress.positionMs, progress.bufferedMs, progress.durationMs, state.isPlaying,
                                segments = if (settings.sbEnabled) state.segments else emptyList(),
                                chapters = if (settings.seekbarChapters) state.details?.chapters.orEmpty() else emptyList(),
                                scrubMs = scrubMs, onScrub = { scrubMs = it; interaction++ }, onSeek = { manager.seekTo(it) },
                                modifier = Modifier.weight(1f).padding(horizontal = 12.dp), ink = Color.White,
                            )
                            Text(Format.position(progress.durationMs), color = Color.White.copy(alpha = 0.75f), fontSize = 13.sp, maxLines = 1)
                        }
                        Spacer(Modifier.width(4.dp))
                        if (state.details?.chapters?.isNotEmpty() == true && !settings.hideChapters) IconButton(onClick = { interaction++; onOpenChapters() }, modifier = Modifier.width(40.dp)) { Icon(Lucide.ListVideo, tr("Chapters"), Modifier.size(20.dp), tint = Color.White) }
                        CaptionsButton(manager, state, Color.White) { interaction++ }
                        IconButton(onClick = { interaction++; onOpenSettings() }, modifier = Modifier.width(40.dp)) { Icon(Lucide.Settings, tr("Settings"), Modifier.size(20.dp), tint = Color.White) }
                        IconButton(onClick = { interaction++; onToggleFullscreen() }, modifier = Modifier.width(40.dp)) { Icon(Lucide.Minimize, tr("Fullscreen"), Modifier.size(20.dp), tint = Color.White) }
                    }
                }
            }
        }

        // A thin line stays in fullscreen while the controls are away.
        if (fullscreen && settings.progressWhenHidden && !live && !visible && scrubMs == null && progress.durationMs > 0) {
            Box(Modifier.align(Alignment.BottomStart).fillMaxWidth((progress.positionMs.toFloat() / progress.durationMs).coerceIn(0f, 1f)).height(2.dp).background(Iruka.pal.accent))
        }

        // Scrub preview, over the film where the finger is.
        scrubMs?.let { ms ->
            val frac = (ms.toFloat() / progress.durationMs.coerceAtLeast(1)).coerceIn(0f, 1f)
            val previewW = 170.dp
            val x = (maxWidth * frac - previewW / 2).coerceIn(8.dp, (maxWidth - previewW - 8.dp).coerceAtLeast(8.dp))
            ScrubPreview(
                ms, state.details?.storyboards.orEmpty(), state.details?.chapters.orEmpty(), showThumbnail = settings.seekbarThumbnails,
                modifier = Modifier.align(Alignment.BottomStart).offset(x = x, y = if (fullscreen) (-116).dp else (-10).dp).width(previewW),
            )
        }

        // SponsorBlock skip prompt.
        AnimatedVisibility(
            state.skipPrompt != null,
            Modifier.align(Alignment.BottomEnd).padding(end = 12.dp, bottom = if (fullscreen) 124.dp else 12.dp),
            enter = slideInHorizontally { it / 2 } + fadeIn(), exit = slideOutHorizontally { it / 2 } + fadeOut(),
        ) {
            val seg = state.skipPrompt
            Row(
                Modifier.pressable(onClick = { manager.skipPrompted() }, sink = 0.94f, corner = 100.dp).glass(Kind.Film, shadow = 0.dp).padding(start = 14.dp, end = 10.dp, top = 9.dp, bottom = 9.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(8.dp).clip(CircleShape).background(Color(seg?.category?.color ?: 0xFF00D400)))
                Spacer(Modifier.width(8.dp))
                Text(if (seg?.isHighlight == true) tr("Skip to highlight") else tr("Skip {0}", seg?.category?.label?.let { tr(it).lowercase() } ?: tr("segment")), color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                Icon(Lucide.ChevronsRight, null, Modifier.size(20.dp), tint = Color.White)
            }
        }

        // Error overlay.
        state.error?.let { err ->
            com.streamtube.app.ui.components.RetryWhenOnline { manager.retry() }
            Column(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.85f)).padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Text(err, color = Color.White, style = MaterialTheme.typography.bodyMedium, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
                Spacer(Modifier.height(12.dp))
                com.streamtube.app.ui.components.Button(onClick = { manager.retry() }) { Text(tr("Retry")) }
            }
        }
    }
}

/** A round button over the film. */
@Composable
internal fun FilmButton(icon: ImageVector, desc: String, size: androidx.compose.ui.unit.Dp, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Box(modifier.size(size).pressable(onClick = onClick, sink = 0.86f, corner = size / 2).glass(Kind.Film, shadow = 0.dp), contentAlignment = Alignment.Center) {
        Icon(icon, desc, Modifier.size(size * 0.52f), tint = Color.White)
    }
}

@Composable
private fun Pill(content: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit) {
    Row(
        Modifier.glass(Kind.Film, shadow = 0.dp).padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp), content = content,
    )
}

private fun currentBrightness(context: Context): Float {
    val activity = context as? Activity ?: return 0.5f
    val b = activity.window.attributes.screenBrightness
    if (b >= 0) return b
    return runCatching {
        android.provider.Settings.System.getInt(context.contentResolver, android.provider.Settings.System.SCREEN_BRIGHTNESS) / 255f
    }.getOrDefault(0.5f)
}

private fun setBrightness(context: Context, value: Float) {
    val activity = context as? Activity ?: return
    val lp = activity.window.attributes
    lp.screenBrightness = value
    activity.window.attributes = lp
}

