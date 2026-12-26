package com.streamtube.app.ui.components

import android.text.format.DateUtils
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import com.streamtube.app.data.BellLevel
import com.streamtube.app.data.Note
import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.LocalActions
import com.streamtube.app.ui.LocalContainer
import com.streamtube.app.ui.LocalSettings
import com.streamtube.app.ui.icons.Lucide
import com.streamtube.app.ui.look.Iruka
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/** What the channels of the user brought, newest first (the desktop's `src/ui/app/bell.rs`). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BellSheet(onDismiss: () -> Unit) {
    val c = LocalContainer.current
    val actions = LocalActions.current
    val p = Iruka.pal
    val state by c.bell.state.collectAsState()
    val hideShorts = LocalSettings.current.hideShorts
    LaunchedEffect(Unit) { c.bell.opened() }
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(tr("Notifications"), Modifier.weight(1f), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
            if (state.loading) CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp)
            TextButton(onClick = { onDismiss(); actions.openSubscriptionsManager() }) {
                Icon(Lucide.BellRing, null, Modifier.size(18.dp))
                Spacer(Modifier.width(8.dp))
                Text(tr("Who may notify you"))
            }
        }
        val notes = state.notes.filter { !(hideShorts && it.isShort) }
        if (notes.isEmpty()) {
            Column(Modifier.fillMaxWidth().padding(horizontal = 28.dp, vertical = 36.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(14.dp)) {
                Icon(Lucide.Bell, null, Modifier.size(32.dp), tint = p.text3)
                Text(
                    when {
                        state.loading -> tr("Loading…")
                        state.failed -> tr("Could not load your notifications")
                        c.bell.ofAccount -> tr("Nothing new yet")
                        else -> tr("Turn on the bell of a channel you subscribe to, and what it brings shows here")
                    },
                    style = MaterialTheme.typography.bodyMedium, color = p.text2, textAlign = TextAlign.Center,
                )
            }
        } else LazyColumn(Modifier.weight(1f, fill = false).padding(horizontal = 6.dp)) {
            items(notes, key = { it.id }) { n ->
                NoteRow(n) {
                    c.bell.followed(n)
                    onDismiss()
                    if (!actions.handleLink(n.url)) actions.openUrl(n.url)
                }
            }
        }
        Spacer(Modifier.height(8.dp))
    }
}

/** Whose, what and when, with the picture of the video. */
@Composable
private fun NoteRow(n: Note, onClick: () -> Unit) {
    val p = Iruka.pal
    Row(
        Modifier.fillMaxWidth().pressable(onClick = onClick, sink = 0.985f, corner = 14.dp).padding(start = 4.dp, end = 10.dp, top = 10.dp, bottom = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // the dot of one that was not opened yet
        Box(Modifier.size(6.dp, 40.dp), contentAlignment = Alignment.Center) {
            if (!n.read) Box(Modifier.size(6.dp).background(p.accent, CircleShape))
        }
        Avatar(n.avatar, 40.dp)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(n.text, style = MaterialTheme.typography.bodyMedium, color = if (n.read) p.text2 else p.text, maxLines = 3, overflow = TextOverflow.Ellipsis)
            val time = if (n.at > 0) DateUtils.getRelativeTimeSpanString(n.at, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString() else n.said
            Text(time, style = MaterialTheme.typography.bodySmall, color = p.text3)
        }
        if (n.picture != null) AsyncImage(
            n.picture, null, contentScale = ContentScale.Crop,
            modifier = Modifier.size(92.dp, 52.dp).clip(RoundedCornerShape(Iruka.look.corner(8f))).background(p.text.copy(alpha = 0.08f)),
        )
    }
}

val BellLevel.icon: ImageVector
    get() = when (this) {
        BellLevel.All -> Lucide.BellRing
        BellLevel.Some -> Lucide.Bell
        BellLevel.None -> Lucide.BellOff
    }

/** [ofAccount]: YouTube picks what matters; without an account only live streams are "some". */
fun BellLevel.label(ofAccount: Boolean): String = when (this) {
    BellLevel.All -> tr("All")
    BellLevel.Some -> if (ofAccount) tr("Personalized") else tr("Live streams only")
    BellLevel.None -> tr("None")
}

/** The "UC…" of a channel's address, or nothing. */
internal fun String.channelId(): String = substringAfter("/channel/", "").substringBefore('/').substringBefore('?')

/** Whether [channelId] can have a bell here: not where the bell is off in the settings. */
@Composable
private fun hasBell(channelId: String) = LocalSettings.current.bell && channelId.startsWith("UC")

/** The bell of one channel, with a menu of what it may tell about. Nothing where the bell is off in the settings. */
@Composable
fun BellButton(channelId: String, name: String, modifier: Modifier = Modifier) {
    if (!hasBell(channelId)) return
    val c = LocalContainer.current
    val levels by c.bell.levels.collectAsState()
    val now = c.bell.level(channelId, levels)
    var open by remember { mutableStateOf(false) }
    Box(modifier) {
        IconButton(onClick = { open = true }) {
            Icon((now ?: BellLevel.Some).icon, tr("Notifications"), tint = if (now == BellLevel.None || now == null) Iruka.pal.text3 else Iruka.pal.text)
        }
        BellMenu(channelId, name, open, { open = false })
    }
}

/**
 * The subscribe button of a video. Once subscribed it shows how the bell of the channel stands, and a tap opens its
 * menu, with unsubscribing at the end: like YouTube's, so a tap on the bell never unsubscribes.
 */
@Composable
fun SubscribeBell(channelId: String, name: String, subscribed: Boolean, onToggle: () -> Unit, compact: Boolean = false) {
    if (!hasBell(channelId)) return SubscribeButton(subscribed, onToggle, compact)
    val c = LocalContainer.current
    val levels by c.bell.levels.collectAsState()
    var open by remember { mutableStateOf(false) }
    Box {
        SubscribeButton(subscribed, { if (subscribed) open = true else onToggle() }, compact, (c.bell.level(channelId, levels) ?: BellLevel.Some).icon)
        BellMenu(channelId, name, open, { open = false }, onUnsubscribe = onToggle)
    }
}

@Composable
private fun BellMenu(channelId: String, name: String, open: Boolean, onClose: () -> Unit, onUnsubscribe: (() -> Unit)? = null) {
    val c = LocalContainer.current
    val actions = LocalActions.current
    val levels by c.bell.levels.collectAsState()
    val now = c.bell.level(channelId, levels)
    // the account's bell may stand otherwise than it did last time
    LaunchedEffect(open) { if (open) c.scope.launch { c.bell.learn(channelId) } }
    DropdownMenu(open, onClose) {
        for (level in BellLevel.entries) DropdownMenuItem(
            { Text(level.label(c.bell.ofAccount)) },
            {
                onClose()
                if (level != now) c.scope.launch {
                    val said = try {
                        c.bell.setLevel(channelId, level)
                        if (level == BellLevel.None) tr("No notifications from {0}", name) else tr("Notifications from {0}: {1}", name, level.label(c.bell.ofAccount))
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Exception) {
                        tr("Couldn't change the notifications: {0}", com.streamtube.app.ui.describe(e))
                    }
                    actions.toast(said)
                }
            },
            leadingIcon = { Icon(level.icon, null) },
            trailingIcon = if (level == now) ({ Icon(Lucide.Check, null, Modifier.size(18.dp)) }) else null,
        )
        if (onUnsubscribe != null) DropdownMenuItem({ Text(tr("Unsubscribe")) }, { onClose(); onUnsubscribe() }, leadingIcon = { Icon(Lucide.X, null) })
    }
}
