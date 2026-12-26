package com.streamtube.app.ui.screens.library

import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.icons.Lucide
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import com.streamtube.app.ui.components.DropdownMenu
import com.streamtube.app.ui.components.SearchField
import com.streamtube.app.ui.components.DropdownMenuItem
import androidx.compose.material3.Icon
import com.streamtube.app.ui.components.IconButton
import androidx.compose.material3.MaterialTheme
import com.streamtube.app.ui.components.RadioButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.streamtube.app.ui.LocalActions
import com.streamtube.app.ui.LocalContainer
import com.streamtube.app.ui.components.Avatar
import com.streamtube.app.ui.components.BackTopBar
import com.streamtube.app.ui.components.StateMessage
import com.streamtube.app.ui.components.SubscribeButton
import com.streamtube.app.ui.theme.StreamTubeTheme
import kotlinx.coroutines.launch

/** Every subscribed channel, with search, sort and unsubscribe. */
@Composable
fun ChannelsScreen() {
    val c = LocalContainer.current
    val actions = LocalActions.current
    val subs by c.library.subscriptions.collectAsState(null)
    var query by rememberSaveable { mutableStateOf("") }
    var sort by rememberSaveable { mutableStateOf(0) }
    var sortMenu by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val sorts = listOf("A–Z", tr("Most recently subscribed"), tr("Oldest first"))

    Column(Modifier.fillMaxSize()) {
        BackTopBar(tr("Subscriptions"), subs?.let { tr("{0} channels", it.size) }) {
            IconButton(onClick = { actions.openSettings("backup") }) { Icon(Lucide.Upload, tr("Import or export")) }
            Box {
                IconButton(onClick = { sortMenu = true }) { Icon(Lucide.ArrowDownWideNarrow, tr("Sort")) }
                DropdownMenu(sortMenu, { sortMenu = false }) {
                    sorts.forEachIndexed { i, label ->
                        DropdownMenuItem({ Text(label) }, { sort = i; sortMenu = false }, leadingIcon = { RadioButton(sort == i, null) })
                    }
                }
            }
        }
        SearchField(query, tr("Search subscriptions")) { query = it }
        val list = subs
        val shown = remember(list, query, sort) {
            val q = query.trim().lowercase()
            val f = list.orEmpty().filter { q.isEmpty() || it.name.lowercase().contains(q) }
            when (sort) {
                1 -> f.sortedByDescending { it.subscribedAt }
                2 -> f.sortedBy { it.subscribedAt }
                else -> f.sortedBy { it.name.lowercase() }
            }
        }
        when {
            list == null -> Unit
            list.isEmpty() -> StateMessage(
                Lucide.Tv, tr("No subscriptions"),
                tr("Import them from YouTube (Google Takeout), NewPipe, FreeTube or an OPML file."),
                actionLabel = tr("Import"), onAction = { actions.openSettings("backup") },
            )
            else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(vertical = 8.dp)) {
                items(shown, key = { it.channelUrl }) { s ->
                    Row(
                        Modifier.fillMaxWidth().animateItem().clickable { actions.openChannel(s.channelUrl, s.name) }.padding(horizontal = 16.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Avatar(s.avatar, 44.dp)
                        Spacer(Modifier.width(14.dp))
                        Text(s.name, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                        Spacer(Modifier.width(8.dp))
                        SubscribeButton(true, {
                            scope.launch { c.library.unsubscribe(s.channelUrl) }
                            actions.toast(tr("Unsubscribed from {0}", s.name), tr("Undo")) {
                                scope.launch { c.db.subscriptions().upsert(s) }
                            }
                        }, compact = true)
                    }
                }
            }
        }
    }
}
