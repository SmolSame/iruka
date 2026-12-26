package com.streamtube.app.ui.screens.library

import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.components.LocalBottomSpace
import com.streamtube.app.ui.icons.Lucide
import androidx.compose.ui.platform.LocalResources
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import com.streamtube.app.ui.components.AlertDialog
import com.streamtube.app.ui.components.Button
import com.streamtube.app.ui.components.DropdownMenu
import com.streamtube.app.ui.components.DropdownMenuItem
import com.streamtube.app.ui.components.FilledTonalButton
import androidx.compose.material3.Icon
import com.streamtube.app.ui.components.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import com.streamtube.app.ui.components.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.streamtube.app.data.db.AppDatabase
import com.streamtube.app.data.db.shownName
import com.streamtube.app.data.db.PlaylistVideo
import com.streamtube.app.ui.LocalActions
import com.streamtube.app.ui.LocalContainer
import com.streamtube.app.ui.components.BackTopBar
import com.streamtube.app.ui.components.NameDialog
import com.streamtube.app.ui.components.PlaylistThumb
import com.streamtube.app.ui.components.StateMessage
import com.streamtube.app.ui.components.VideoRow
import com.streamtube.app.util.Format
import kotlinx.coroutines.launch

/**
 * Drag to reorder inside a LazyColumn: the dragged row follows the finger and swaps
 * with a neighbour once it passes the neighbour's middle.
 */
internal class ReorderState(val list: LazyListState, private val onMove: (from: Int, to: Int) -> Unit) {
    var draggingKey by mutableStateOf<Any?>(null)
        private set
    var offset by mutableFloatStateOf(0f)
        private set

    fun start(key: Any) { draggingKey = key; offset = 0f }

    fun drag(dy: Float) {
        val key = draggingKey ?: return
        offset += dy
        val items = list.layoutInfo.visibleItemsInfo
        val cur = items.firstOrNull { it.key == key } ?: return
        val center = cur.offset + offset + cur.size / 2f
        val target = items.firstOrNull { it.key != key && it.contentType == cur.contentType && center.toInt() in it.offset..(it.offset + it.size) } ?: return
        val movedDown = target.index > cur.index
        if ((movedDown && center > target.offset + target.size / 2f) || (!movedDown && center < target.offset + target.size / 2f)) {
            onMove(cur.index, target.index)
            offset += (cur.offset - target.offset).toFloat()
        }
    }

    fun end() { draggingKey = null; offset = 0f }
}

@Composable
fun LocalPlaylistScreen(id: Long) {
    val c = LocalContainer.current
    val actions = LocalActions.current
    val playlist by c.library.playlist(id).collectAsState(null)
    val videos by c.library.playlistVideos(id).collectAsState(null)
    val progress by c.library.progress.collectAsState(emptyMap())
    val scope = rememberCoroutineScope()
    var menu by remember { mutableStateOf(false) }
    var renaming by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf(false) }
    val order = remember { mutableStateListOf<PlaylistVideo>() }
    val listState = rememberLazyListState()
    val headerCount = 1
    val reorder = remember(listState) {
        ReorderState(listState) { from, to ->
            val f = from - headerCount
            val t = to - headerCount
            if (f in order.indices && t in order.indices) order.add(t, order.removeAt(f))
        }
    }
    LaunchedEffect(videos) { if (reorder.draggingKey == null) videos?.let {
        // in one step: the list must never be laid out while it is half replaced
        androidx.compose.runtime.snapshots.Snapshot.withMutableSnapshot { order.clear(); order.addAll(it) }
    } }
    val haptics = LocalHapticFeedback.current
    val system = playlist?.system != 0
    val name = playlist?.shownName ?: when (id) { AppDatabase.WATCH_LATER -> tr("Watch later"); AppDatabase.LIKED -> tr("Liked videos"); else -> "" }
    val items = order.map { it.toVideo() }

    Column(Modifier.fillMaxSize()) {
        BackTopBar("") {
            Box {
                IconButton(onClick = { menu = true }) { Icon(Lucide.EllipsisVertical, tr("More")) }
                DropdownMenu(menu, { menu = false }) {
                    if (!system) DropdownMenuItem({ Text(tr("Rename")) }, { menu = false; renaming = true }, leadingIcon = { Icon(Lucide.Pencil, null) })
                    DropdownMenuItem({ Text(tr("Share as YouTube link")) }, {
                        menu = false
                        if (items.isNotEmpty()) actions.share(name, "https://www.youtube.com/watch_videos?video_ids=" + items.take(50).joinToString(",") { it.id })
                    }, leadingIcon = { Icon(Lucide.Share2, null) })
                    if (system) DropdownMenuItem({ Text(tr("Remove all videos")) }, { menu = false; deleting = true }, leadingIcon = { Icon(Lucide.ListX, null) })
                    else DropdownMenuItem({ Text(tr("Delete playlist")) }, { menu = false; deleting = true }, leadingIcon = { Icon(Lucide.Trash2, null) })
                }
            }
        }
        LazyColumn(Modifier.fillMaxSize(), state = listState, contentPadding = PaddingValues(bottom = LocalBottomSpace.current + 24.dp)) {
            item(key = "header", contentType = "header") {
                Column(Modifier.padding(horizontal = 16.dp).padding(bottom = 12.dp)) {
                    PlaylistThumb(order.firstOrNull()?.thumbnail, order.size.toLong(), Modifier.fillMaxWidth(), RoundedCornerShape(12.dp))
                    Spacer(Modifier.height(14.dp))
                    Text(name, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                    Spacer(Modifier.height(4.dp))
                    val dur = order.sumOf { it.durationSec }
                    Text(
                        Format.meta(tr("Private"), Format.videos(LocalResources.current, order.size.toLong()), if (dur > 0) Format.duration(dur) else null),
                        style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(14.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Button(onClick = { items.firstOrNull()?.let { actions.playVideo(it, items, name) } }, enabled = items.isNotEmpty(), modifier = Modifier.weight(1f)) {
                            Icon(Lucide.SolidPlay, null, Modifier.size(20.dp)); Spacer(Modifier.width(6.dp)); Text(tr("Play all"))
                        }
                        FilledTonalButton(onClick = { val s = items.shuffled(); s.firstOrNull()?.let { actions.playVideo(it, s, name) } }, enabled = items.isNotEmpty(), modifier = Modifier.weight(1f)) {
                            Icon(Lucide.Shuffle, null, Modifier.size(20.dp)); Spacer(Modifier.width(6.dp)); Text(tr("Shuffle"))
                        }
                    }
                }
            }
            if (videos != null && order.isEmpty()) item(key = "empty") {
                StateMessage(Lucide.SquarePlay, tr("No videos yet"), tr("Save videos here from the menu of any video."))
            }
            itemsIndexed(order, key = { _, v -> v.videoId }, contentType = { _, _ -> "video" }) { _, v ->
                val dragging = reorder.draggingKey == v.videoId
                val video = v.toVideo()
                Box(
                    Modifier
                        .zIndex(if (dragging) 1f else 0f)
                        .graphicsLayer { translationY = if (dragging) reorder.offset else 0f }
                        .then(if (dragging) Modifier.shadow(8.dp).background(MaterialTheme.colorScheme.surfaceContainerHigh) else Modifier.background(MaterialTheme.colorScheme.background))
                        .then(if (dragging) Modifier else Modifier.animateItem())
                ) {
                    VideoRow(
                        video, progress = progress[v.videoId] ?: 0f, queue = items, queueTitle = name, playlistId = id,
                        leading = {
                            Box(
                                Modifier.size(28.dp, 48.dp).pointerInput(v.videoId) {
                                    detectDragGesturesAfterLongPress(
                                        onDragStart = { haptics.performHapticFeedback(HapticFeedbackType.LongPress); reorder.start(v.videoId) },
                                        onDrag = { change, amount -> change.consume(); reorder.drag(amount.y) },
                                        onDragEnd = {
                                            reorder.end()
                                            val ids = order.map { it.videoId }
                                            scope.launch { c.library.reorderPlaylist(id, ids) }
                                        },
                                        onDragCancel = { reorder.end() },
                                    )
                                },
                                contentAlignment = Alignment.Center,
                            ) { Icon(Lucide.GripHorizontal, tr("Hold and drag to reorder"), tint = MaterialTheme.colorScheme.onSurfaceVariant) }
                        },
                        onClick = { actions.playVideo(video, items, name) },
                    )
                }
            }
        }
    }
    if (renaming) NameDialog(tr("Rename playlist"), name, tr("Save"), onDismiss = { renaming = false }) { n ->
        renaming = false
        scope.launch { c.library.renamePlaylist(id, n) }
    }
    if (deleting) AlertDialog(
        onDismissRequest = { deleting = false },
        title = { Text(if (system) tr("Remove all videos?") else tr("Delete \"{0}\"?", name)) },
        text = { Text(if (system) tr("Every video will be removed from {0}.", name) else tr("The playlist and its list of videos will be deleted. This can't be undone.")) },
        confirmButton = {
            TextButton(onClick = {
                deleting = false
                scope.launch {
                    if (system) c.db.playlists().clearVideos(id)
                    else { c.library.deletePlaylist(id); actions.back() }
                }
            }) { Text(if (system) tr("Remove") else tr("Delete")) }
        },
        dismissButton = { TextButton(onClick = { deleting = false }) { Text(tr("Cancel")) } },
    )
}
