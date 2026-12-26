package com.streamtube.app.ui.components

import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.icons.Lucide
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.streamtube.app.data.db.AppDatabase
import com.streamtube.app.data.db.shownName
import com.streamtube.app.data.model.VideoItem
import com.streamtube.app.ui.LocalActions
import com.streamtube.app.ui.LocalContainer
import com.streamtube.app.ui.LocalSettings
import kotlinx.coroutines.launch

/** Long-press / three-dot menu of a video. */
@Composable
fun VideoMenuSheet(
    video: VideoItem,
    playlistId: Long?,
    fromHistory: Boolean = false,
    onDismiss: () -> Unit,
    onSave: () -> Unit,
    onDownload: () -> Unit,
) {
    val c = LocalContainer.current
    val actions = LocalActions.current
    // Actions run on the app scope (c.scope): each item closes the menu, which would cancel a scope of its own first.
    val playing = c.player.state.collectAsState().value.current != null
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = androidx.compose.material3.rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            VideoThumbnail(video, Modifier.width(112.dp), shape = RoundedCornerShape(8.dp), showBadges = false)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(video.title, style = MaterialTheme.typography.titleSmall, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(video.channelName, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
            }
        }
        Hairline(Modifier.padding(vertical = 6.dp))
        Column(Modifier.navigationBarsPadding().padding(bottom = 8.dp)) {
            if (playlistId != null) {
                val liked = playlistId == com.streamtube.app.data.db.AppDatabase.LIKED
                val watchLater = playlistId == com.streamtube.app.data.db.AppDatabase.WATCH_LATER
                val label = when { liked -> tr("Remove from Liked videos"); watchLater -> tr("Remove from Watch later"); else -> tr("Remove from playlist") }
                MenuItem(Lucide.Trash2, label) {
                    c.scope.launch {
                        val msg = if (liked) c.engagement.rate(video, com.streamtube.app.data.Rating.None)
                        else { c.library.removeFromPlaylist(playlistId, video.id); null }
                        actions.toast(msg ?: tr("Removed"), if (msg == null) tr("Undo") else null) {
                            c.scope.launch {
                                if (liked) c.engagement.rate(video, com.streamtube.app.data.Rating.Liked)
                                else c.library.addToPlaylist(playlistId, video)
                            }
                        }
                    }
                    onDismiss()
                }
            }
            if (playing) {
                MenuItem(Lucide.ListMusic, tr("Play next in queue")) { c.player.addToQueue(video, next = true); actions.toast(tr("Playing next")); onDismiss() }
                MenuItem(Lucide.ListVideo, tr("Add to queue")) { c.player.addToQueue(video, next = false); actions.toast(tr("Added to queue")); onDismiss() }
            }
            MenuItem(Lucide.Headphones, tr("Play as audio")) {
                actions.playVideo(video)
                c.player.setAudioOnly(true)
                onDismiss()
            }
            MenuItem(Lucide.Clock, tr("Save to Watch later")) {
                c.scope.launch {
                    val added = c.library.toggleWatchLater(video)
                    actions.toast(if (added) tr("Saved to Watch later") else tr("Removed from Watch later"))
                }
                onDismiss()
            }
            MenuItem(Lucide.ListPlus, tr("Save to playlist")) { onDismiss(); onSave() }
            if (!video.isLive) MenuItem(Lucide.Download, tr("Download")) { onDismiss(); onDownload() }
            MenuItem(Lucide.Share2, tr("Share")) { actions.share(video.title, video.url); onDismiss() }
            if (!fromHistory) MenuItem(Lucide.CircleSlash, tr("Not interested")) {
                val id = video.id
                c.scope.launch {
                    c.settings.edit { it[com.streamtube.app.data.prefs.K.notInterested] = (it[com.streamtube.app.data.prefs.K.notInterested] ?: emptySet()) + id }
                    actions.toast(tr("Video removed. You won't see it in your feeds again."), tr("Undo")) {
                        c.scope.launch { c.settings.edit { it[com.streamtube.app.data.prefs.K.notInterested] = (it[com.streamtube.app.data.prefs.K.notInterested] ?: emptySet()) - id } }
                    }
                }
                onDismiss()
            }
            if (video.channelUrl.isNotBlank()) {
                MenuItem(Lucide.UserRound, tr("Go to channel")) { actions.openChannel(video.channelUrl, video.channelName); onDismiss() }
                MenuItem(Lucide.Ban, tr("Don't recommend channel")) {
                    c.scope.launch { c.library.block(video.channelUrl, video.channelName) }
                    actions.toast(tr("{0} is blocked. Unblock it in Settings › Feed & content.", video.channelName))
                    onDismiss()
                }
            }
            if (fromHistory) MenuItem(Lucide.Trash2, tr("Remove from watch history")) {
                c.scope.launch {
                    val entry = c.db.history().get(video.id)
                    c.library.removeFromHistory(video.id)
                    if (entry != null) actions.toast(tr("Removed from watch history"), tr("Undo")) { c.scope.launch { c.db.history().upsert(entry) } }
                }
                onDismiss()
            }
        }
    }
}

@Composable
fun MenuItem(icon: ImageVector, label: String, onClick: () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp).pressable(onClick = onClick, sink = 0.985f, corner = 10.dp).padding(horizontal = 12.dp, vertical = 13.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(icon, null)
        Spacer(Modifier.width(20.dp))
        Text(label, style = MaterialTheme.typography.bodyLarge)
    }
}

/** Pick local playlists for a video, or create a new one. */
@Composable
fun SaveToPlaylistSheet(video: VideoItem, onDismiss: () -> Unit) {
    val c = LocalContainer.current
    val actions = LocalActions.current
    val scope = rememberCoroutineScope()
    val playlists by c.library.playlists.collectAsState(emptyList())
    var member by remember { mutableStateOf<Set<Long>>(emptySet()) }
    var creating by remember { mutableStateOf(false) }
    LaunchedEffect(video.id) { member = c.library.playlistsContaining(video.id) }
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Text(tr("Save video to..."), style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp))
        LazyColumn(Modifier.navigationBarsPadding()) {
            items(playlists.filter { it.id != AppDatabase.LIKED }, key = { it.id }) { p ->
                val on = p.id in member
                Row(
                    Modifier.fillMaxWidth().clickable {
                        scope.launch {
                            if (on) c.library.removeFromPlaylist(p.id, video.id) else c.library.addToPlaylist(p.id, video)
                            member = c.library.playlistsContaining(video.id)
                            actions.toast(if (on) tr("Removed from {0}", p.shownName) else tr("Saved to {0}", p.shownName))
                        }
                    }.padding(horizontal = 20.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(if (on) Lucide.SquareCheckBig else Lucide.Square, null, tint = if (on) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant)
                    Spacer(Modifier.width(20.dp))
                    Text(p.shownName, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
                    Text("${p.count}", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            item { MenuItem(Lucide.Plus, tr("New playlist")) { creating = true } }
        }
    }
    if (creating) NameDialog(tr("New playlist"), "", tr("Create"), onDismiss = { creating = false }) { name ->
        scope.launch {
            val id = c.library.createPlaylist(name)
            c.library.addToPlaylist(id, video)
            member = c.library.playlistsContaining(video.id)
            actions.toast(tr("Saved to {0}", name))
        }
        creating = false
    }
}

@Composable
fun NameDialog(title: String, initial: String, confirm: String, onDismiss: () -> Unit, onConfirm: (String) -> Unit) {
    var text by remember { mutableStateOf(initial) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { OutlinedTextField(text, { text = it }, singleLine = true, label = { Text(tr("Name")) }, modifier = Modifier.fillMaxWidth()) },
        confirmButton = { TextButton(onClick = { onConfirm(text.trim()) }, enabled = text.isNotBlank()) { Text(confirm) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(tr("Cancel")) } },
    )
}

/** Quality picker before a download starts. */
@Composable
fun DownloadDialog(video: VideoItem, onDismiss: () -> Unit) {
    val c = LocalContainer.current
    val s = LocalSettings.current
    val actions = LocalActions.current
    val qualities = listOf(2160, 1440, 1080, 720, 480, 360, 240, 144)
    var quality by remember { mutableIntStateOf(s.dlQuality) }
    var audio by remember { mutableStateOf(s.dlAudioOnly) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(tr("Download")) },
        text = {
            Column {
                Text(video.title, style = MaterialTheme.typography.bodyMedium, maxLines = 2, overflow = TextOverflow.Ellipsis, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Row(Modifier.fillMaxWidth().clickable { audio = !audio }.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(tr("Audio only (M4A)"), modifier = Modifier.weight(1f))
                    Switch(audio, { audio = it })
                }
                if (!audio) qualities.forEach { q ->
                    Row(Modifier.fillMaxWidth().clickable { quality = q }, verticalAlignment = Alignment.CenterVertically) {
                        RadioButton(quality == q, { quality = q })
                        Text(if (q >= 2160) "${q}p (4K)" else "${q}p")
                    }
                }
                Text(
                    tr("If a quality isn't available, the closest lower one is used."),
                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 6.dp),
                )
            }
        },
        confirmButton = {
            TextButton(onClick = {
                // The app scope: closing the dialog would cancel a scope of its own before the download is queued.
                c.scope.launch { c.downloads.enqueue(video, audio, quality) }
                actions.toast(tr("Download started"), tr("View")) { actions.openDownloads() }
                onDismiss()
            }) { Text(tr("Download")) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(tr("Cancel")) } },
    )
}
