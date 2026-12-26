package com.streamtube.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.streamtube.app.data.update.NewsItem
import com.streamtube.app.data.update.NewsVersion
import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.icons.Lucide
import com.streamtube.app.ui.look.Iruka

/** The icons whats-new.json may name. */
internal val NEWS_ICONS: Map<String, ImageVector> = mapOf(
    "bell" to Lucide.Bell, "droplets" to Lucide.Droplets, "gauge" to Lucide.Gauge, "globe" to Lucide.Globe, "house" to Lucide.House,
    "languages" to Lucide.Languages, "list-video" to Lucide.ListVideo, "palette" to Lucide.Palette, "play" to Lucide.Play,
    "smartphone" to Lucide.MonitorSmartphone, "sparkles" to Lucide.Sparkles, "thumbs-down" to Lucide.ThumbsDown, "tv" to Lucide.Tv, "users" to Lucide.UsersRound, "zap" to Lucide.Zap,
)

/** What the newest [count] of [versions] brought; [since], the version that was updated, makes it one list. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WhatsNewSheet(versions: List<NewsVersion>, count: Int, since: String?, onAll: () -> Unit, onDismiss: () -> Unit) {
    val newest = versions.firstOrNull() ?: return
    val p = Iruka.pal
    val several = since != null && count in 2..versions.size
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Text(
            if (several) tr("Everything new since Iruka {0}", since.orEmpty()) else tr("What's new in Iruka {0}", newest.version), Modifier.padding(start = 22.dp, end = 22.dp, top = 6.dp),
            style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold,
        )
        Text(
            if (several) tr("{0} versions, up to {1}", count, newest.version) else newest.date, Modifier.padding(start = 22.dp, end = 22.dp, top = 2.dp, bottom = 14.dp),
            style = MaterialTheme.typography.bodySmall, color = p.text3,
        )
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 22.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
            if (several) NewsList(versions.take(count))
            else versions.take(count).forEachIndexed { n, v ->
                // The newest one is named by the title.
                if (n > 0) Row(Modifier.padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text("Iruka ${v.version}", style = MaterialTheme.typography.labelLarge, color = p.text2)
                    Box(Modifier.weight(1f).height(1.dp).background(p.text.copy(alpha = 0.12f)))
                }
                NewsList(listOf(v))
            }
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            if (count < versions.size) TextButton(onClick = onAll) { Text(tr("Earlier versions")) }
            Box(Modifier.weight(1f))
            Button(onClick = onDismiss) { Text(tr("Got it")) }
        }
    }
}

/** What [versions] brought, one below the other. With several, each says which one it came with. */
@Composable
fun NewsList(versions: List<NewsVersion>) {
    val vietnamese = LocalConfiguration.current.locales[0].language == "vi"
    Column(verticalArrangement = Arrangement.spacedBy(18.dp)) {
        for (v in versions) for (item in v.items) NewsRow(item, vietnamese, v.version.takeIf { versions.size > 1 })
    }
}

@Composable
private fun NewsRow(item: NewsItem, vietnamese: Boolean, version: String?) {
    val p = Iruka.pal
    val (title, text) = if (vietnamese) item.vi else item.en
    Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
        Box(Modifier.size(42.dp).background(p.accent.copy(alpha = 0.16f), RoundedCornerShape(Iruka.look.corner(13f))), contentAlignment = Alignment.Center) {
            Icon(NEWS_ICONS[item.icon] ?: Lucide.Sparkles, null, Modifier.size(21.dp), tint = p.accent)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(title, Modifier.weight(1f), style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                if (version != null) Text(version, style = MaterialTheme.typography.labelSmall, color = p.text3)
            }
            Text(text, style = MaterialTheme.typography.bodyMedium, color = p.text2)
        }
    }
}
