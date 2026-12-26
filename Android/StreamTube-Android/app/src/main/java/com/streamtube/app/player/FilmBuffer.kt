package com.streamtube.app.player

import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.LoadControl
import androidx.media3.exoplayer.upstream.DefaultAllocator

/** Seconds of film where fetching starts again, and where it stops, for the "Buffer" setting. */
internal fun bufferSeconds(kind: String): Pair<Int, Int> = when (kind) {
    "short" -> 8 to 20
    "long" -> 60 to 120
    else -> 15 to 50
}

/** Fetches as much film ahead as the settings say. A change counts at once, also for the video that is playing. */
@UnstableApi
class FilmBuffer(private val kind: () -> String) : DefaultLoadControl(
    DefaultAllocator(true, C.DEFAULT_BUFFER_SEGMENT_SIZE),
    /* minBufferMs = */ 15_000, /* maxBufferMs = */ 120_000,
    /* bufferForPlaybackMs = */ 1_000, /* bufferForPlaybackAfterRebufferMs = */ 2_000,
    /* targetBufferBytes = */ C.LENGTH_UNSET, /* prioritizeTimeOverSizeThresholds = */ false,
    /* backBufferDurationMs = */ 0, /* retainBackBufferFromKeyframe = */ false,
) {
    private var filling = true

    override fun shouldContinueLoading(parameters: LoadControl.Parameters): Boolean {
        val (from, to) = bufferSeconds(kind())
        val ahead = parameters.bufferedDurationUs / 1_000_000
        if (ahead >= to) filling = false else if (ahead < from) filling = true
        // Always asked, so that its own count of memory stays right.
        val room = super.shouldContinueLoading(parameters)
        return room && filling
    }
}
