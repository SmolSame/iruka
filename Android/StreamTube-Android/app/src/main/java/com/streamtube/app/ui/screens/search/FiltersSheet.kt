package com.streamtube.app.ui.screens.search

import com.streamtube.app.i18n.tr
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import com.streamtube.app.ui.components.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import com.streamtube.app.ui.components.ModalBottomSheet
import androidx.compose.material3.Text
import com.streamtube.app.ui.components.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.streamtube.app.data.innertube.SearchFilters
import com.streamtube.app.ui.components.Chip

private val SORTS get() = listOf(tr("Relevance"), tr("Rating"), tr("Upload date"), tr("View count"))
private val DATES get() = listOf(tr("Any time"), tr("Last hour"), tr("Today"), tr("This week"), tr("This month"), tr("This year"))
private val TYPES get() = listOf(tr("All"), tr("Video"), tr("Channel"), tr("Playlist"), tr("Movie"))
private val DURATIONS get() = listOf(tr("Any"), tr("Under 4 minutes"), tr("4–20 minutes"), tr("Over 20 minutes"))
/** The duration chips in reading order, and the value YouTube uses for each. */
private val DURATION_VALUES = listOf(0, 1, 3, 2)

/** YouTube's "Search filters" sheet. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun FiltersSheet(current: SearchFilters, onDismiss: () -> Unit, onApply: (SearchFilters) -> Unit) {
    var f by remember { mutableStateOf(current) }
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).navigationBarsPadding().padding(horizontal = 20.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(tr("Search filters"), style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
                TextButton(onClick = { f = SearchFilters() }, enabled = !f.isDefault) { Text(tr("Reset")) }
            }
            Section(tr("Sort by")) { SORTS.forEachIndexed { i, l -> Chip(l, f.sort == i) { f = f.copy(sort = i) } } }
            Section(tr("Upload date")) { DATES.forEachIndexed { i, l -> Chip(l, f.date == i) { f = f.copy(date = i) } } }
            Section(tr("Type")) { TYPES.forEachIndexed { i, l -> Chip(l, f.type == i) { f = f.copy(type = i) } } }
            Section(tr("Duration")) { DURATIONS.forEachIndexed { i, l -> val v = DURATION_VALUES[i]; Chip(l, f.duration == v) { f = f.copy(duration = v) } } }
            Section(tr("Features")) {
                Chip(tr("Live"), f.live) { f = f.copy(live = !f.live) }
                Chip("4K", f.fourK) { f = f.copy(fourK = !f.fourK) }
                Chip("HD", f.hd) { f = f.copy(hd = !f.hd) }
                Chip(tr("Subtitles/CC"), f.subtitles) { f = f.copy(subtitles = !f.subtitles) }
                Chip(tr("Creative Commons"), f.creativeCommons) { f = f.copy(creativeCommons = !f.creativeCommons) }
                Chip("HDR", f.hdr) { f = f.copy(hdr = !f.hdr) }
            }
            Spacer(Modifier.height(20.dp))
            Button(onClick = { onApply(f) }, modifier = Modifier.fillMaxWidth().height(48.dp)) { Text(tr("Apply")) }
            Spacer(Modifier.height(16.dp))
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Section(title: String, content: @Composable () -> Unit) {
    Text(title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 16.dp, bottom = 8.dp))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { content() }
}
