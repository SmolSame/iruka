package com.streamtube.app.ui.screens.watch

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.SingletonImageLoader
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.toBitmap
import com.streamtube.app.data.model.Chapter
import com.streamtube.app.data.model.StoryboardSet
import com.streamtube.app.data.services.Segment
import com.streamtube.app.util.Format
import com.streamtube.app.ui.look.Kind
import com.streamtube.app.ui.look.glass
import androidx.compose.foundation.layout.Row

/** The preview bubble above the seek bar while scrubbing: storyboard frame, time, chapter. */
@Composable
fun ScrubPreview(
    scrubMs: Long,
    storyboards: List<StoryboardSet>,
    chapters: List<Chapter>,
    showThumbnail: Boolean,
    modifier: Modifier = Modifier,
) {
    val board = remember(storyboards) { storyboards.filter { it.frameWidth > 0 }.minByOrNull { kotlin.math.abs(it.frameWidth - 200) } }
    val chapter = chapters.lastOrNull { it.startSec * 1000 <= scrubMs }
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        if (showThumbnail && board != null) {
            StoryboardFrame(board, scrubMs, Modifier.clip(RoundedCornerShape(12.dp)).border(1.5.dp, Color.White.copy(alpha = 0.9f), RoundedCornerShape(12.dp)))
            Box(Modifier.height(6.dp))
        }
        Row(Modifier.glass(Kind.Film, shadow = 0.dp).padding(horizontal = 12.dp, vertical = 5.dp)) {
            Text(Format.position(scrubMs), color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            if (chapter != null) Text(
                chapter.title, color = Color.White.copy(alpha = 0.85f), fontSize = 13.sp,
                maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(start = 8.dp).widthIn(max = 130.dp),
            )
        }
    }
}

private val sheetCache = mutableStateMapOf<String, ImageBitmap>()

@Composable
private fun StoryboardFrame(board: StoryboardSet, positionMs: Long, modifier: Modifier) {
    val perPage = (board.framesPerPageX * board.framesPerPageY).coerceAtLeast(1)
    val index = if (board.durationPerFrameMs > 0) (positionMs / board.durationPerFrameMs).toInt().coerceIn(0, (board.totalCount - 1).coerceAtLeast(0)) else 0
    val page = (index / perPage).coerceIn(0, board.urls.lastIndex.coerceAtLeast(0))
    val inPage = index % perPage
    val url = board.urls.getOrNull(page)
    val context = LocalContext.current
    val image by produceState(url?.let { sheetCache[it] }, url) {
        if (url == null || sheetCache[url] != null) { value = url?.let { sheetCache[it] }; return@produceState }
        val req = ImageRequest.Builder(context).data(url).allowHardware(false).build()
        val r = SingletonImageLoader.get(context).execute(req)
        if (r is SuccessResult) {
            val bmp = r.image.toBitmap().asImageBitmap()
            sheetCache[url] = bmp
            value = bmp
        }
    }
    val w = 160.dp
    val h = w * board.frameHeight / board.frameWidth.coerceAtLeast(1)
    Canvas(modifier.size(w, h).background(Color.Black)) {
        val img = image ?: return@Canvas
        val col = inPage % board.framesPerPageX
        val row = inPage / board.framesPerPageX
        val fw = img.width / board.framesPerPageX
        val fh = img.height / board.framesPerPageY
        drawImage(img, IntOffset(col * fw, row * fh), IntSize(fw, fh), dstSize = IntSize(size.width.toInt(), size.height.toInt()))
    }
}

