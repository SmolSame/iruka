package com.streamtube.app.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.BasicAlertDialog
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SheetState
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.streamtube.app.ui.look.Iruka
import com.streamtube.app.ui.look.Kind
import com.streamtube.app.ui.look.LocalUnder
import com.streamtube.app.ui.look.glass
import com.streamtube.app.ui.look.glider
import com.streamtube.app.ui.look.rememberGlider
import com.streamtube.app.ui.look.slab
import com.streamtube.app.ui.look.tinted

// The app's own buttons, switches, menus, dialogs and sheets. They have the names and the order of
// arguments of Material's, whose behaviour in windows of their own (focus, back, insets) they keep.

@Composable
fun IconButton(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable () -> Unit) {
    Box(
        modifier.size(44.dp).alpha(if (enabled) 1f else 0.38f).pressable(onClick = onClick, enabled = enabled, sink = 0.86f, corner = 22.dp),
        contentAlignment = Alignment.Center,
    ) { content() }
}

@Composable
private fun WordButton(onClick: () -> Unit, modifier: Modifier, enabled: Boolean, ink: Color, wide: Dp, content: @Composable RowScope.() -> Unit) {
    Row(
        Modifier.pressable(onClick = onClick, enabled = enabled, sink = 0.95f, corner = 100.dp).alpha(if (enabled) 1f else 0.4f)
            .then(modifier).heightIn(min = 40.dp).padding(horizontal = wide, vertical = 9.dp),
        horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically,
    ) {
        CompositionLocalProvider(LocalContentColor provides ink, LocalTextStyle provides MaterialTheme.typography.labelLarge) { content() }
    }
}

@Composable
fun TextButton(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable RowScope.() -> Unit) =
    WordButton(onClick, modifier, enabled, Iruka.pal.accent, 14.dp, content)

/** The one important button of a page. */
@Composable
fun Button(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable RowScope.() -> Unit) =
    WordButton(onClick, modifier.tinted(Iruka.pal.accent), enabled, Iruka.pal.onAccent, 20.dp, content)

@Composable
fun FilledTonalButton(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable RowScope.() -> Unit) =
    WordButton(onClick, modifier.slab(100.dp), enabled, Iruka.pal.text, 20.dp, content)

@Composable
fun OutlinedButton(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable RowScope.() -> Unit) =
    FilledTonalButton(onClick, modifier, enabled, content)

/** A drop that runs from one end to the other, stretched while it moves. */
@Composable
fun Switch(checked: Boolean, onCheckedChange: ((Boolean) -> Unit)?, modifier: Modifier = Modifier, enabled: Boolean = true) {
    val p = Iruka.pal
    val look = Iruka.look
    val at by animateFloatAsState(if (checked) 1f else 0f, look.spring(520f, 0.72f), label = "switch")
    Box(
        modifier.then(if (onCheckedChange != null) Modifier.toggleable(checked, remember { MutableInteractionSource() }, null, enabled, Role.Switch, onCheckedChange) else Modifier)
            .size(44.dp, 26.dp).alpha(if (enabled) 1f else 0.5f)
            .drawBehind {
                val t = at.coerceIn(0f, 1f)
                val round = CornerRadius(size.height / 2)
                drawRoundRect(lerp(p.text3.copy(alpha = 0.38f), p.accent, t), cornerRadius = round)
                if (look.glass) drawRoundRect(Color.White.copy(alpha = 0.22f * look.rim), Offset(0.5f, 0.5f), Size(size.width - 1f, size.height - 1f), round, Stroke(1.dp.toPx()))
                val gap = 3.dp.toPx()
                val knob = size.height - gap * 2
                val stretch = knob * 0.42f * 4f * t * (1f - t)
                val x = gap + (size.width - gap * 2 - knob) * at
                drawRoundRect(lerp(Color.White, p.onAccent, t), Offset(x - stretch / 2, gap), Size(knob + stretch, knob), CornerRadius(knob / 2))
            },
    )
}

@Composable
fun RadioButton(selected: Boolean, onClick: (() -> Unit)?, modifier: Modifier = Modifier) {
    val p = Iruka.pal
    val at by animateFloatAsState(if (selected) 1f else 0f, Iruka.look.spring(600f, 0.6f), label = "radio")
    Box(
        modifier.then(if (onClick != null) Modifier.selectable(selected, remember { MutableInteractionSource() }, null, true, Role.RadioButton, onClick) else Modifier)
            .padding(if (onClick != null) 12.dp else 2.dp).size(20.dp)
            .drawBehind {
                val r = size.minDimension / 2
                val w = 1.8.dp.toPx()
                drawCircle(lerp(p.text3, p.accent, at.coerceIn(0f, 1f)), r - w / 2, style = Stroke(w))
                if (at > 0.01f) drawCircle(p.accent, r * 0.52f * at)
            },
    )
}

/** A plain line with a drop on it. */
@Composable
fun Slider(
    value: Float,
    onValueChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    valueRange: ClosedFloatingPointRange<Float> = 0f..1f,
    onValueChangeFinished: (() -> Unit)? = null,
) {
    val p = Iruka.pal
    val change by rememberUpdatedState(onValueChange)
    val done by rememberUpdatedState(onValueChangeFinished)
    var wide by remember { mutableIntStateOf(1) }
    var held by remember { mutableIntStateOf(0) }
    val press by animateFloatAsState(if (held > 0) 1f else 0f, Iruka.look.spring(500f, 0.6f), label = "slider")
    val span = valueRange.endInclusive - valueRange.start
    fun at(x: Float) = valueRange.start + span * (x / wide).coerceIn(0f, 1f)
    Box(
        modifier.fillMaxWidth().height(36.dp).alpha(if (enabled) 1f else 0.4f).onSizeChanged { wide = it.width.coerceAtLeast(1) }
            .semantics(mergeDescendants = true) {
                progressBarRangeInfo = ProgressBarRangeInfo(value, valueRange)
                setProgress { change(it.coerceIn(valueRange)); done?.invoke(); true }
            }
            .then(if (!enabled) Modifier else Modifier
                .pointerInput(valueRange) {
                    detectTapGestures(onPress = { held++; tryAwaitRelease(); held-- }, onTap = { change(at(it.x)); done?.invoke() })
                }
                .pointerInput(valueRange) {
                    detectHorizontalDragGestures(
                        onDragStart = { held++; change(at(it.x)) }, onDragEnd = { held--; done?.invoke() }, onDragCancel = { held--; done?.invoke() },
                    ) { c, _ -> c.consume(); change(at(c.position.x)) }
                })
            .drawBehind {
                val knob = (8.5f + 2f * press).dp.toPx()
                val y = size.height / 2
                val h = 4.dp.toPx()
                val x = knob + (size.width - knob * 2) * ((value - valueRange.start) / span).coerceIn(0f, 1f)
                drawRoundRect(p.text3.copy(alpha = 0.32f), Offset(0f, y - h / 2), Size(size.width, h), CornerRadius(h / 2))
                drawRoundRect(p.accent, Offset(0f, y - h / 2), Size(x, h), CornerRadius(h / 2))
                drawCircle(p.accent, knob, Offset(x, y))
                drawCircle(Color.White.copy(alpha = 0.3f), knob - 0.5.dp.toPx(), Offset(x, y), style = Stroke(1.dp.toPx()))
            },
    )
}

/** A choice of two to four things side by side, the highlight flowing between them. */
@Composable
fun Segmented(labels: List<String>, selected: Int, modifier: Modifier = Modifier, onSelect: (Int) -> Unit) {
    val p = Iruka.pal
    val g = rememberGlider()
    Row(modifier.slab(100.dp, 0.06f).padding(3.dp).glider(g, p.accent, 100.dp)) {
        labels.forEachIndexed { i, label ->
            val on = i == selected
            val ink by animateColorAsState(if (on) p.onAccent else p.text, label = "segInk")
            Box(
                with(g) { Modifier.weight(1f).mark(on) }.pressable(onClick = { onSelect(i) }, sink = 0.95f, corner = 100.dp, highlight = !on, role = Role.RadioButton).padding(horizontal = 6.dp, vertical = 8.dp),
                contentAlignment = Alignment.Center,
            ) { androidx.compose.material3.Text(label, style = MaterialTheme.typography.labelLarge, color = ink, maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis) }
        }
    }
}

@Composable
fun DropdownMenu(
    expanded: Boolean, onDismissRequest: () -> Unit, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit,
) {
    androidx.compose.material3.DropdownMenu(
        expanded, onDismissRequest,
        modifier = Modifier.glass(Kind.Panel, Iruka.look.corner(16f), LocalUnder.current, shadow = 0.dp).then(modifier),
        shape = androidx.compose.foundation.shape.RoundedCornerShape(Iruka.look.corner(16f)),
        containerColor = Color.Transparent, tonalElevation = 0.dp, shadowElevation = 0.dp, content = content,
    )
}

@Composable
fun DropdownMenuItem(
    text: @Composable () -> Unit, onClick: () -> Unit, modifier: Modifier = Modifier,
    leadingIcon: (@Composable () -> Unit)? = null, trailingIcon: (@Composable () -> Unit)? = null, enabled: Boolean = true,
) {
    Row(
        modifier.fillMaxWidth().padding(horizontal = 6.dp).alpha(if (enabled) 1f else 0.45f)
            .pressable(onClick = onClick, enabled = enabled, sink = 0.98f, corner = 10.dp)
            .heightIn(min = 44.dp).widthIn(min = 150.dp, max = 280.dp).padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leadingIcon != null) {
            Box(Modifier.size(20.dp), propagateMinConstraints = true) { leadingIcon() }
            Spacer(Modifier.width(14.dp))
        }
        Box(Modifier.weight(1f)) { CompositionLocalProvider(LocalTextStyle provides MaterialTheme.typography.bodyLarge) { text() } }
        if (trailingIcon != null) { Spacer(Modifier.width(12.dp)); trailingIcon() }
    }
}

@Composable
fun AlertDialog(
    onDismissRequest: () -> Unit,
    confirmButton: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    dismissButton: (@Composable () -> Unit)? = null,
    title: (@Composable () -> Unit)? = null,
    text: (@Composable () -> Unit)? = null,
) {
    BasicAlertDialog(onDismissRequest, modifier) {
        Column(Modifier.widthIn(min = 280.dp, max = 460.dp).glass(Kind.Panel, Iruka.look.corner(26f), LocalUnder.current).padding(start = 22.dp, end = 22.dp, top = 20.dp, bottom = 12.dp)) {
            if (title != null) CompositionLocalProvider(LocalTextStyle provides MaterialTheme.typography.titleLarge, LocalContentColor provides Iruka.pal.text) { title() }
            if (text != null) {
                Spacer(Modifier.height(12.dp))
                Box(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                    CompositionLocalProvider(LocalTextStyle provides MaterialTheme.typography.bodyMedium, LocalContentColor provides Iruka.pal.text) { text() }
                }
            }
            Spacer(Modifier.height(14.dp))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) { dismissButton?.invoke(); confirmButton() }
        }
    }
}

/** A sheet from below: a piece of glass that floats a little off the edges, as the bars do. */
@Composable
fun ModalBottomSheet(
    onDismissRequest: () -> Unit,
    sheetState: SheetState = rememberModalBottomSheetState(),
    sheetMaxWidth: Dp = BottomSheetDefaults.SheetMaxWidth,
    content: @Composable ColumnScope.() -> Unit,
) {
    val radius = Iruka.look.corner(28f)
    val shape: Shape = androidx.compose.foundation.shape.RoundedCornerShape(radius)
    androidx.compose.material3.ModalBottomSheet(
        onDismissRequest, sheetState = sheetState, sheetMaxWidth = sheetMaxWidth, shape = shape,
        containerColor = Color.Transparent, contentColor = Iruka.pal.text, tonalElevation = 0.dp,
        scrimColor = Color.Black.copy(alpha = 0.38f), dragHandle = null, contentWindowInsets = { WindowInsets(0, 0, 0, 0) },
    ) {
        Column(
            // a tall sheet ends under the clock, not behind it
            Modifier.statusBarsPadding().padding(horizontal = 8.dp).navigationBarsPadding().padding(bottom = 8.dp).fillMaxWidth()
                .glass(Kind.Panel, radius, LocalUnder.current, shadow = 0.dp).clip(shape),
        ) {
            Box(Modifier.align(Alignment.CenterHorizontally).padding(top = 9.dp, bottom = 7.dp).size(34.dp, 4.dp).clip(CircleShape).background(Iruka.pal.text3.copy(alpha = 0.6f)))
            content()
        }
    }
}

/** Something round to press that lies in a page: a button of glass with an icon. */
@Composable
fun RoundGlass(onClick: () -> Unit, modifier: Modifier = Modifier, size: Dp = 40.dp, content: @Composable BoxScope.() -> Unit) {
    Box(modifier.size(size).pressable(onClick = onClick, sink = 0.88f, corner = size / 2).slab(size / 2), contentAlignment = Alignment.Center, content = content)
}
