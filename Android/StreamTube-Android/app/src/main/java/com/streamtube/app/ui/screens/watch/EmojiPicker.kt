package com.streamtube.app.ui.screens.watch

import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import com.streamtube.app.data.innertube.EmojiGroup
import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.components.pressable
import com.streamtube.app.ui.icons.Lucide
import com.streamtube.app.ui.look.Iruka

/** The ordinary emojis by group, from emoji/emoji.txt, which the desktop app reads too. */
internal fun ordinaryEmojis(context: Context): List<Pair<String, List<String>>> = ordinary ?: runCatching {
    context.assets.open("emoji.txt").bufferedReader().useLines { lines ->
        lines.mapNotNull { l -> l.split('\t', limit = 2).takeIf { it.size == 2 }?.let { it[0] to it[1].split(' ') } }.toList()
    }
}.getOrDefault(emptyList()).also { ordinary = it }

private var ordinary: List<Pair<String, List<String>>>? = null

/**
 * The emojis to choose from while writing in a live chat: [theirs], the channel's own and YouTube's
 * (null while they are being asked for), and the ordinary ones. [onPick] gets what goes into the text.
 */
@Composable
internal fun EmojiPicker(theirs: List<EmojiGroup>?, onLocked: () -> Unit, onPick: (String) -> Unit) {
    val p = Iruka.pal
    val context = LocalContext.current
    val common = remember { ordinaryEmojis(context) }
    // by name: the channel's groups arrive later and move the others along
    var at by rememberSaveable { mutableStateOf<String?>(null) }
    val names = theirs.orEmpty().indices.map { "their-$it" } + common.map { it.first }
    val open = at?.takeIf { it in names } ?: names.firstOrNull() ?: return
    val grid = rememberLazyGridState()
    LaunchedEffect(open) { grid.scrollToItem(0) }
    Column(Modifier.fillMaxWidth().height(250.dp).background(MaterialTheme.colorScheme.surfaceContainer)) {
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 8.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            names.forEachIndexed { i, name ->
                val group = theirs.orEmpty().getOrNull(i)
                Box(
                    Modifier.size(40.dp).background(if (name == open) p.text.copy(alpha = 0.14f) else androidx.compose.ui.graphics.Color.Transparent, androidx.compose.foundation.shape.RoundedCornerShape(10.dp))
                        .pressable(onClick = { at = name }, corner = 10.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    if (group != null) AsyncImage(group.emojis[0].picture, group.name, Modifier.size(24.dp))
                    else Text(common[i - theirs.orEmpty().size].second[0], fontSize = 20.sp)
                }
            }
        }
        if (theirs == null) Text(tr("Loading the channel's emojis…"), Modifier.padding(horizontal = 14.dp, vertical = 2.dp), style = MaterialTheme.typography.bodySmall, color = p.text2)
        LazyVerticalGrid(GridCells.Adaptive(44.dp), Modifier.weight(1f).padding(horizontal = 6.dp), grid) {
            val group = theirs.orEmpty().getOrNull(names.indexOf(open))
            if (group != null) items(group.emojis.size) { i ->
                val e = group.emojis[i]
                Box(Modifier.aspectRatio(1f).pressable(onClick = { if (e.locked) onLocked() else onPick(e.code) }, corner = 10.dp), contentAlignment = Alignment.Center) {
                    AsyncImage(e.picture, e.code, Modifier.size(28.dp).alpha(if (e.locked) 0.35f else 1f))
                    if (e.locked) Icon(Lucide.Lock, null, Modifier.align(Alignment.BottomEnd).padding(5.dp).size(12.dp), tint = p.text2)
                }
            } else {
                val list = common.first { it.first == open }.second
                items(list.size) { i ->
                    Box(Modifier.aspectRatio(1f).pressable(onClick = { onPick(list[i]) }, corner = 10.dp), contentAlignment = Alignment.Center) { Text(list[i], fontSize = 24.sp) }
                }
            }
        }
    }
}
