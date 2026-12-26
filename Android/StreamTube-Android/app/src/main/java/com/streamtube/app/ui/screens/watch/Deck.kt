package com.streamtube.app.ui.screens.watch

import android.graphics.Bitmap
import android.view.TextureView
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.streamtube.app.data.services.Segment
import com.streamtube.app.i18n.tr
import com.streamtube.app.player.PlayerManager
import com.streamtube.app.player.PlayerState
import com.streamtube.app.ui.LocalActions
import com.streamtube.app.ui.LocalSettings
import com.streamtube.app.ui.components.IconButton
import com.streamtube.app.ui.components.pressable
import com.streamtube.app.ui.icons.Lucide
import com.streamtube.app.ui.look.FilmLight
import com.streamtube.app.ui.look.Iruka
import com.streamtube.app.util.Format
import kotlinx.coroutines.delay

/** What the film and the controls under it share. */
@Stable
class PlayerUi {
    /** where the finger on the seek bar is */
    var scrubMs by mutableStateOf<Long?>(null)
    /** the controls over the film are shown */
    var visible by mutableStateOf(true)
    /** counts what the user does, to keep them shown a little longer */
    var interaction by mutableIntStateOf(0)
}

/** Room for the seek bar and the buttons under the film. */
internal val DeckHeight = 80.dp

/** The controls under the film, as on the desktop: nothing lies on the picture. */
@Composable
internal fun Deck(
    manager: PlayerManager,
    state: PlayerState,
    ui: PlayerUi,
    onFullscreen: () -> Unit,
    onSettings: () -> Unit,
    onChapters: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val settings = LocalSettings.current
    val pal = Iruka.pal
    val progress by manager.progress.collectAsState()
    val live = state.current?.isLive == true
    Column(modifier.fillMaxWidth()) {
        if (live) Spacer(Modifier.height(SeaBarHeight / 2))
        else SeaBar(
            progress.positionMs, progress.bufferedMs, progress.durationMs, state.isPlaying,
            segments = if (settings.sbEnabled) state.segments else emptyList<Segment>(),
            chapters = if (settings.seekbarChapters) state.details?.chapters.orEmpty() else emptyList(),
            scrubMs = ui.scrubMs, onScrub = { ui.scrubMs = it }, onSeek = { manager.seekTo(it) },
        )
        Row(Modifier.fillMaxWidth().height(44.dp), verticalAlignment = Alignment.CenterVertically) {
            PlayButton(manager, state, 44.dp, 22.dp, pal.text)
            if (state.hasNext) IconButton(onClick = { manager.next() }) { Icon(Lucide.SkipForward, tr("Next"), Modifier.size(20.dp), tint = pal.text) }
            Spacer(Modifier.width(6.dp))
            if (live) LiveBadge() else Text(
                Format.position(ui.scrubMs ?: progress.positionMs) + " / " + Format.position(progress.durationMs),
                style = MaterialTheme.typography.labelMedium, color = pal.text2, maxLines = 1,
            )
            val chapter = state.details?.chapters.orEmpty().lastOrNull { it.startSec * 1000 <= (ui.scrubMs ?: progress.positionMs) }
            if (chapter != null && !settings.hideChapters) Row(
                Modifier.weight(1f).padding(start = 4.dp).pressable(onClick = onChapters, sink = 0.96f, corner = 14.dp).padding(horizontal = 6.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(chapter.title, Modifier.weight(1f, false), style = MaterialTheme.typography.labelMedium, color = pal.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Icon(Lucide.ChevronRight, null, Modifier.size(14.dp), tint = pal.text2)
            } else Spacer(Modifier.weight(1f))
            CaptionsButton(manager, state, pal.text)
            IconButton(onClick = onSettings, modifier = Modifier.width(40.dp)) { Icon(Lucide.Settings, tr("Settings"), Modifier.size(20.dp), tint = pal.text) }
            IconButton(onClick = onFullscreen, modifier = Modifier.width(40.dp)) { Icon(Lucide.Maximize, tr("Fullscreen"), Modifier.size(20.dp), tint = pal.text) }
        }
    }
}

@Composable
internal fun LiveBadge() {
    Box(Modifier.background(Color(0xFFCC0000), CircleShape).padding(horizontal = 8.dp, vertical = 3.dp)) {
        Text(tr("LIVE"), color = Color.White, fontSize = 11.sp, lineHeight = 14.sp, fontWeight = FontWeight.Bold)
    }
}

/** Play and pause turning into each other, with the spinner around them while loading. */
@Composable
internal fun PlayButton(manager: PlayerManager, state: PlayerState, size: Dp, icon: Dp, ink: Color, modifier: Modifier = Modifier, onPress: () -> Unit = {}) {
    Box(modifier.size(size).pressable(onClick = { manager.togglePlay(); onPress() }, sink = 0.86f, corner = size / 2), contentAlignment = Alignment.Center) {
        if (state.buffering || state.loading) CircularProgressIndicator(Modifier.size(icon * 1.15f), color = ink, strokeWidth = 2.5.dp, trackColor = ink.copy(alpha = 0.15f))
        else AnimatedContent(
            when { state.ended -> 2; state.isPlaying -> 1; else -> 0 },
            transitionSpec = { (scaleIn(initialScale = 0.5f) + fadeIn()) togetherWith (scaleOut(targetScale = 0.5f) + fadeOut()) }, label = "playIcon",
        ) { s ->
            Icon(when (s) { 2 -> Lucide.RotateCcw; 1 -> Lucide.SolidPause; else -> Lucide.SolidPlay }, tr(if (s == 1) tr("Pause") else tr("Play")), Modifier.size(icon), tint = ink)
        }
    }
}

@Composable
internal fun CaptionsButton(manager: PlayerManager, state: PlayerState, ink: Color, onPress: () -> Unit = {}) {
    val actions = LocalActions.current
    val on = state.selectedCaption != null || state.translatedTo != null
    IconButton(modifier = Modifier.width(40.dp), onClick = {
        onPress()
        when {
            state.captions.isEmpty() -> actions.toast(tr("Captions aren't available for this video"))
            on -> manager.selectCaption(null)
            else -> manager.selectCaption(state.captions.firstOrNull { it.language?.startsWith(java.util.Locale.getDefault().language) == true }?.id ?: state.captions.first().id)
        }
    }) {
        Icon(if (on) Lucide.Captions else Lucide.CaptionsOff, tr("Captions"), Modifier.size(20.dp), tint = ink.copy(alpha = if (state.captions.isEmpty()) 0.4f else 1f))
    }
}

/**
 * Lets [light] follow the film on [film]: a tiny copy of the picture now and then, a few frames to
 * run on to its colours, then rest. Nothing at all happens while [on] is false or the film stands still.
 */
@Composable
internal fun FollowFilm(light: FilmLight, film: () -> TextureView?, on: Boolean, playing: Boolean, videoId: String) {
    val still = !Iruka.look.moves
    val latestFilm by rememberUpdatedState(film)
    if (!FilmLight.AVAILABLE || !on) return
    LaunchedEffect(light, playing, videoId, still) {
        val copy = Bitmap.createBitmap(FilmLight.COLUMNS, FilmLight.ROWS, Bitmap.Config.ARGB_8888)
        // paused: twice is enough to catch a seek or the first picture
        var looks = if (playing) Int.MAX_VALUE else 2
        while (looks-- > 0) {
            val view = latestFilm()
            if (view != null && view.isAvailable) {
                view.getBitmap(copy)
                light.look(copy)
                var last = 0L
                while (withFrameNanos { now -> light.flow(if (last == 0L) 0.016f else (now - last) / 1e9f, still).also { last = now } }) delay(24)
            }
            delay(1300)
        }
    }
}
