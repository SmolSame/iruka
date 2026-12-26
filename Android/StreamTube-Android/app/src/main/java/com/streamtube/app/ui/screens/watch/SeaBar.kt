package com.streamtube.app.ui.screens.watch

import androidx.compose.animation.core.withInfiniteAnimationFrameNanos
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.unit.dp
import com.streamtube.app.data.model.Chapter
import com.streamtube.app.data.services.Segment
import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.look.Iruka
import com.streamtube.app.ui.look.Sea
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull

internal val SeaBarHeight = 34.dp

/** The seek bar: the surface of water, or a plain line where the look has no water in it. */
@Composable
fun SeaBar(
    positionMs: Long,
    bufferedMs: Long,
    durationMs: Long,
    playing: Boolean,
    segments: List<Segment>,
    chapters: List<Chapter>,
    scrubMs: Long?,
    onScrub: (Long?) -> Unit,
    onSeek: (Long) -> Unit,
    modifier: Modifier = Modifier,
    ink: Color = Iruka.pal.text,
) {
    val look = Iruka.look
    val accent = Iruka.pal.accent
    val dur = durationMs.coerceAtLeast(1)
    val latestDur by rememberUpdatedState(dur)
    val scrub by rememberUpdatedState(onScrub)
    val seek by rememberUpdatedState(onSeek)
    val waves = look.waterBar && look.moves
    val at = ((scrubMs ?: positionMs).toFloat() / dur).coerceIn(0f, 1f)
    val input by rememberUpdatedState(Sea.Input(at, if (scrubMs != null) at else null, playing && look.lively, waves))
    val sea = remember { Sea() }
    var frame by remember { mutableIntStateOf(0) }
    var wide by remember { mutableStateOf(0f) }
    LaunchedEffect(sea) {
        var last = 0L
        while (true) {
            withInfiniteAnimationFrameNanos { now ->
                sea.advance(if (last == 0L) 0f else (now - last) / 1e9f, input, wide)
                last = now
                frame++
            }
            when (sea.motion) {
                Sea.Motion.Lively -> {}
                // the slow swell needs few frames, unless a finger comes
                Sea.Motion.Calm -> withTimeoutOrNull(38) { snapshotFlow { input.touch }.first { it != null } }
                // nothing is drawn until something changes
                Sea.Motion.Still -> { snapshotFlow { input to wide }.drop(1).first(); last = 0L }
            }
        }
    }
    val marks = remember(segments, dur) { segments.filter { !it.isHighlight }.map { Triple(it.startMs.toFloat() / dur, it.endMs.toFloat() / dur, Color(it.category.color)) } }
    val points = remember(segments, dur) { segments.filter { it.isHighlight }.map { it.startMs.toFloat() / dur to Color(it.category.color) } }
    val cuts = remember(chapters, dur) { chapters.map { it.startSec * 1000f / dur } }
    val line = Sea.Look(accent, ink, cuts, (bufferedMs.toFloat() / dur).coerceIn(0f, 1f), marks, points)
    val name = tr("Seek bar")
    Canvas(
        modifier.fillMaxWidth().height(SeaBarHeight)
            .semantics {
                contentDescription = name
                progressBarRangeInfo = ProgressBarRangeInfo(at, 0f..1f)
                setProgress { seek((it * latestDur).toLong()); true }
            }
            .pointerInput(Unit) {
                fun time(x: Float) = (x / size.width * latestDur).toLong().coerceIn(0, latestDur)
                awaitEachGesture {
                    val down = awaitFirstDown()
                    down.consume()
                    var to = time(down.position.x)
                    scrub(to)
                    // a finger that goes off up or down still lets go where it was
                    val drag = awaitHorizontalTouchSlopOrCancellation(down.id) { change, _ -> change.consume(); to = time(change.position.x); scrub(to) }
                    if (drag != null) horizontalDrag(drag.id) { it.consume(); to = time(it.position.x); scrub(to) }
                    seek(to)
                    scrub(null)
                }
            },
    ) {
        frame
        val w = size.width / density
        if (w != wide) {
            wide = w
            sea.advance(0f, input, w, shown = false)
        }
        with(sea) { paint(line, size.height / density / 2) }
    }
}
