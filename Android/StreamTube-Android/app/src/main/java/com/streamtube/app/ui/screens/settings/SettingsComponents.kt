package com.streamtube.app.ui.screens.settings

import com.streamtube.app.ui.icons.Lucide
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import com.streamtube.app.ui.components.AlertDialog
import com.streamtube.app.ui.components.DropdownMenu
import com.streamtube.app.ui.components.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import com.streamtube.app.ui.components.RadioButton
import com.streamtube.app.ui.components.Switch
import androidx.compose.material3.Text
import com.streamtube.app.ui.components.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.components.LocalBottomSpace
import com.streamtube.app.ui.components.Segmented
import com.streamtube.app.ui.components.Slider
import com.streamtube.app.ui.components.pressable
import com.streamtube.app.ui.look.Iruka
import com.streamtube.app.ui.look.inkOn
import com.streamtube.app.ui.look.slab
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.conflate

/** One row of a settings page. [search] is the text the settings search matches. */
sealed class PrefItem(val title: String, val search: String) {
    class Group(title: String) : PrefItem(title, "")
    class Toggle(
        title: String,
        val summaryOn: String,
        val summaryOff: String = summaryOn,
        val checked: Boolean,
        val enabled: Boolean = true,
        val icon: ImageVector? = null,
        val onChange: (Boolean) -> Unit,
    ) : PrefItem(title, "$title $summaryOn $summaryOff")

    class Choice(
        title: String,
        val options: List<String>,
        val selected: Int,
        val summary: String? = null,
        val description: String? = null,
        val enabled: Boolean = true,
        val leading: Color? = null,
        val optionDescriptions: List<String>? = null,
        val icon: ImageVector? = null,
        val onSelect: (Int) -> Unit,
    ) : PrefItem(title, "$title ${summary.orEmpty()} ${description.orEmpty()} ${options.joinToString(" ")} ${optionDescriptions.orEmpty().joinToString(" ")}")

    class Input(
        title: String,
        val value: String,
        val summary: String,
        val placeholder: String = "",
        val numeric: Boolean = false,
        val enabled: Boolean = true,
        val onSave: (String) -> Unit,
    ) : PrefItem(title, "$title $summary")

    class Action(
        title: String,
        val summary: String? = null,
        val icon: ImageVector? = null,
        val destructive: Boolean = false,
        val confirm: String? = null,
        val enabled: Boolean = true,
        val onClick: () -> Unit,
    ) : PrefItem(title, "$title ${summary.orEmpty()}")

    /** A number on a line. [onChange] is called while the finger moves. */
    class Slide(
        title: String, val summary: String?, val value: Int, val most: Int, val unit: String,
        val icon: ImageVector? = null, val enabled: Boolean = true, val onChange: (Int) -> Unit,
    ) : PrefItem(title, "$title ${summary.orEmpty()}")

    /** Two to four short options side by side. */
    class Segments(
        title: String, val summary: String?, val options: List<String>, val selected: Int,
        val icon: ImageVector? = null, val enabled: Boolean = true, val onSelect: (Int) -> Unit,
    ) : PrefItem(title, "$title ${summary.orEmpty()} ${options.joinToString(" ")}")

    class Custom(title: String, search: String, val content: @Composable () -> Unit) : PrefItem(title, "$title $search")
}

/** The items of a page, each group a box of its own as on the desktop. */
@Composable
fun PrefList(items: List<PrefItem>, modifier: Modifier = Modifier, header: (@Composable () -> Unit)? = null) {
    val boxes = remember(items) {
        buildList<Pair<PrefItem.Group?, MutableList<PrefItem>>> {
            items.forEach { if (it is PrefItem.Group) add(it to mutableListOf()) else { if (isEmpty()) add(null to mutableListOf()); last().second += it } }
        }
    }
    LazyColumn(modifier, contentPadding = PaddingValues(top = 4.dp, bottom = LocalBottomSpace.current + 24.dp)) {
        if (header != null) item("header") { header() }
        itemsIndexed(boxes, key = { i, it -> "$i:${it.first?.title}" }) { i, (group, rows) ->
            Column {
                if (group != null) PrefRow(group) else if (i == 0) Spacer(Modifier.size(6.dp))
                PrefBox { rows.forEach { PrefRow(it) } }
            }
        }
    }
}

@Composable
fun PrefBox(content: @Composable ColumnScope.() -> Unit) {
    val radius = Iruka.look.corner(18f)
    Column(Modifier.padding(horizontal = 12.dp).fillMaxWidth().slab(radius).clip(RoundedCornerShape(radius)).padding(vertical = 4.dp), content = content)
}

@Composable
fun PrefRow(item: PrefItem) {
    when (item) {
        is PrefItem.Group -> Text(
            tr(item.title), style = MaterialTheme.typography.labelLarge, color = Iruka.pal.text2,
            fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 20.dp, bottom = 8.dp),
        )
        is PrefItem.Toggle -> ToggleRow(item)
        is PrefItem.Choice -> ChoiceRow(item)
        is PrefItem.Input -> InputRow(item)
        is PrefItem.Action -> ActionRow(item)
        is PrefItem.Slide -> SlideRow(item)
        is PrefItem.Segments -> SegmentsRow(item)
        is PrefItem.Custom -> item.content()
    }
}

@Composable
internal fun BaseRow(
    title: String,
    summary: String?,
    enabled: Boolean = true,
    onClick: (() -> Unit)?,
    titleColor: Color = MaterialTheme.colorScheme.onSurface,
    leading: (@Composable () -> Unit)? = null,
    role: Role? = null,
    trailing: (@Composable () -> Unit)? = null,
) {
    val alpha by animateFloatAsState(if (enabled) 1f else 0.38f, label = "prefAlpha")
    Row(
        Modifier.fillMaxWidth().heightIn(min = 58.dp)
            .then(if (onClick != null) Modifier.pressable(onClick = onClick, enabled = enabled, sink = 0.985f, corner = 14.dp, role = role) else Modifier)
            .padding(horizontal = 16.dp, vertical = 11.dp)
            .alpha(alpha),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leading != null) { leading(); Spacer(Modifier.width(16.dp)) }
        Column(Modifier.weight(1f)) {
            Text(tr(title), style = MaterialTheme.typography.bodyLarge, color = titleColor)
            if (!summary.isNullOrBlank()) {
                Spacer(Modifier.size(2.dp))
                Text(tr(summary), style = MaterialTheme.typography.bodySmall, color = Iruka.pal.text2)
            }
        }
        if (trailing != null) { Spacer(Modifier.width(16.dp)); trailing() }
    }
}

@Composable
private fun ToggleRow(p: PrefItem.Toggle) {
    BaseRow(
        p.title, if (p.checked) p.summaryOn else p.summaryOff, p.enabled,
        onClick = { p.onChange(!p.checked) }, role = Role.Switch,
        leading = { PrefIcon(p.icon ?: settingIcon(p.title)) },
    ) {
        Switch(p.checked, onCheckedChange = null, enabled = p.enabled)
    }
}

@Composable
internal fun PrefIcon(icon: ImageVector, tint: Color = MaterialTheme.colorScheme.onSurfaceVariant) {
    Icon(icon, null, Modifier.size(21.dp), tint = tint)
}

@Composable
internal fun ColorDot(color: Color) {
    Box(Modifier.size(14.dp).clip(CircleShape).background(color))
}

@Composable
private fun ChoiceRow(p: PrefItem.Choice) {
    var open by rememberSaveable { mutableStateOf(false) }
    val chevron by animateFloatAsState(if (open) 180f else 0f, label = "choiceChevron")
    val current = p.options.getOrNull(p.selected).orEmpty()
    BaseRow(
        p.title, p.summary ?: p.description, p.enabled, onClick = { open = true },
        leading = { if (p.leading != null) Box(Modifier.size(21.dp), contentAlignment = Alignment.Center) { ColorDot(p.leading) } else PrefIcon(p.icon ?: settingIcon(p.title)) },
        role = Role.DropdownList,
        trailing = {
            Box {
                Row(
                    Modifier.widthIn(max = 168.dp).slab(100.dp, 0.08f)
                        .padding(start = 12.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        tr(current), style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurface,
                        maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false),
                    )
                    Icon(
                        Lucide.ChevronDown, null, tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(20.dp).rotate(chevron),
                    )
                }
                DropdownMenu(
                    expanded = open, onDismissRequest = { open = false },
                    modifier = Modifier.widthIn(min = 200.dp, max = 300.dp).heightIn(max = 420.dp),
                ) {
                    p.options.forEachIndexed { i, label ->
                        val sel = i == p.selected
                        DropdownMenuItem(
                            text = {
                                Column(Modifier.padding(vertical = 4.dp)) {
                                    Text(
                                        tr(label), style = MaterialTheme.typography.bodyLarge,
                                        color = if (sel) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                                        fontWeight = if (sel) FontWeight.SemiBold else FontWeight.Normal,
                                    )
                                    p.optionDescriptions?.getOrNull(i)?.let {
                                        Text(tr(it), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                    }
                                }
                            },
                            trailingIcon = {
                                Box(Modifier.size(20.dp), contentAlignment = Alignment.Center) {
                                    if (sel) Icon(Lucide.Check, null, tint = MaterialTheme.colorScheme.primary, modifier = Modifier.size(20.dp))
                                }
                            },
                            onClick = { open = false; if (!sel) p.onSelect(i) },
                        )
                    }
                }
            }
        },
    )
}

@Composable
private fun InputRow(p: PrefItem.Input) {
    var open by rememberSaveable { mutableStateOf(false) }
    BaseRow(p.title, p.summary, p.enabled, onClick = { open = true }, leading = { PrefIcon(settingIcon(p.title)) })
    if (open) {
        var text by rememberSaveable { mutableStateOf(p.value) }
        AlertDialog(
            onDismissRequest = { open = false },
            title = { Text(tr(p.title)) },
            text = {
                OutlinedTextField(
                    text, { text = it }, singleLine = true, placeholder = { Text(tr(p.placeholder)) },
                    keyboardOptions = KeyboardOptions(keyboardType = if (p.numeric) KeyboardType.Number else KeyboardType.Uri),
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = { TextButton(onClick = { p.onSave(text.trim()); open = false }) { Text(tr("Save")) } },
            dismissButton = { TextButton(onClick = { open = false }) { Text(tr("Cancel")) } },
        )
    }
}

@Composable
private fun ActionRow(p: PrefItem.Action) {
    var confirming by remember { mutableStateOf(false) }
    BaseRow(
        p.title, p.summary, p.enabled,
        onClick = { if (p.confirm != null) confirming = true else p.onClick() },
        titleColor = if (p.destructive) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface,
        leading = { PrefIcon(p.icon ?: settingIcon(p.title), if (p.destructive) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant) },
    )
    if (confirming) AlertDialog(
        onDismissRequest = { confirming = false },
        title = { Text(tr(p.title)) },
        text = { Text(tr(p.confirm.orEmpty())) },
        confirmButton = { TextButton(onClick = { confirming = false; p.onClick() }) { Text(tr(if (p.destructive) tr("Delete") else tr("OK"))) } },
        dismissButton = { TextButton(onClick = { confirming = false }) { Text(tr("Cancel")) } },
    )
}

@Composable
private fun SlideRow(p: PrefItem.Slide) {
    // What the finger shows comes first; the setting follows a little less often.
    var held by remember { mutableStateOf<Int?>(null) }
    val change by rememberUpdatedState(p.onChange)
    LaunchedEffect(Unit) { snapshotFlow { held }.conflate().collect { v -> if (v != null) { change(v); delay(70) } } }
    LaunchedEffect(p.value) { if (held == p.value) held = null }
    val value = held ?: p.value
    val alpha by animateFloatAsState(if (p.enabled) 1f else 0.38f, label = "prefAlpha")
    Row(Modifier.fillMaxWidth().alpha(alpha).padding(start = 16.dp, end = 16.dp, top = 11.dp, bottom = 5.dp)) {
        PrefIcon(p.icon ?: settingIcon(p.title))
        Spacer(Modifier.width(16.dp))
        Column(Modifier.weight(1f)) {
            Row {
                Text(tr(p.title), Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                Text("$value${p.unit}", style = MaterialTheme.typography.bodyMedium, color = Iruka.pal.text2)
            }
            if (p.summary != null) Text(tr(p.summary), style = MaterialTheme.typography.bodySmall, color = Iruka.pal.text2, modifier = Modifier.padding(top = 2.dp))
            Slider(value.toFloat(), { held = it.roundToInt() }, enabled = p.enabled, valueRange = 0f..p.most.toFloat())
        }
    }
}

@Composable
private fun SegmentsRow(p: PrefItem.Segments) {
    val alpha by animateFloatAsState(if (p.enabled) 1f else 0.38f, label = "prefAlpha")
    Row(Modifier.fillMaxWidth().alpha(alpha).padding(horizontal = 16.dp, vertical = 11.dp)) {
        PrefIcon(p.icon ?: settingIcon(p.title))
        Spacer(Modifier.width(16.dp))
        Column(Modifier.weight(1f)) {
            Text(tr(p.title), style = MaterialTheme.typography.bodyLarge)
            if (p.summary != null) Text(tr(p.summary), style = MaterialTheme.typography.bodySmall, color = Iruka.pal.text2, modifier = Modifier.padding(top = 2.dp))
            Segmented(p.options.map { tr(it) }, p.selected, Modifier.padding(top = 9.dp, bottom = 3.dp).fillMaxWidth()) { if (p.enabled) p.onSelect(it) }
        }
    }
}

/** Accent colours as circles, the chosen one in a ring. 0 stands for the theme's own. */
@Composable
internal fun AccentPicker(colors: List<Pair<Long, String>>, selected: Long, own: Color, onPick: (Long) -> Unit) {
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 11.dp)) {
        Row {
            PrefIcon(Lucide.Palette)
            Spacer(Modifier.width(16.dp))
            Column {
                Text(tr("Accent color"), style = MaterialTheme.typography.bodyLarge)
                Text(tr("Switches, highlights, progress and the seek bar"), style = MaterialTheme.typography.bodySmall, color = Iruka.pal.text2)
            }
        }
        Spacer(Modifier.size(12.dp))
        FlowRow(Modifier.padding(start = 37.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            colors.forEach { (argb, name) ->
                val c = if (argb == 0L) own else Color(argb)
                val isSel = argb == selected
                val ring by animateColorAsState(if (isSel) Iruka.pal.text else Color.Transparent, label = "ring")
                Box(
                    Modifier.size(36.dp).pressable(onClick = { onPick(argb) }, sink = 0.85f, corner = 18.dp, role = Role.RadioButton)
                        .border(2.dp, ring, CircleShape).padding(4.dp).clip(CircleShape).background(c),
                    contentAlignment = Alignment.Center,
                ) {
                    if (isSel) Icon(Lucide.Check, tr(name), tint = inkOn(c), modifier = Modifier.size(15.dp))
                    else if (argb == 0L) Icon(Lucide.Droplets, tr(name), tint = inkOn(c), modifier = Modifier.size(15.dp))
                }
            }
        }
    }
}
