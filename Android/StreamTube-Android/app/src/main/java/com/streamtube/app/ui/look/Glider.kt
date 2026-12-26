package com.streamtube.app.ui.look

import androidx.compose.animation.core.Animatable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.Dp
import kotlinx.coroutines.launch

/**
 * The highlight behind the chosen item of a row of tabs. It flows from one to the next: the edge
 * in front runs ahead and the one behind catches up. The row has [glider], the chosen item [mark].
 */
@Stable
class Glider {
    internal var host: LayoutCoordinates? = null
    internal var target by mutableStateOf<Rect?>(null)
    internal val edges = List(4) { Animatable(0f) }
    internal var placed by mutableStateOf(false)

    /** Marks the item the highlight rests behind. */
    fun Modifier.mark(chosen: Boolean): Modifier = if (!chosen) this else onGloballyPositioned { item = it; measure() }

    // The row and its items are placed in no certain order: whichever comes last measures.
    private var item: LayoutCoordinates? = null

    internal fun measure() {
        val row = host?.takeIf { it.isAttached } ?: return
        val c = item?.takeIf { it.isAttached } ?: return
        target = row.localBoundingBoxOf(c, clipBounds = false)
    }
}

@Composable
fun rememberGlider(): Glider = remember { Glider() }

@Composable
fun Modifier.glider(g: Glider, colour: Color, radius: Dp): Modifier {
    val look = Iruka.look
    val dark = Iruka.pal.dark
    val to = g.target
    LaunchedEffect(to) {
        val t = to ?: return@LaunchedEffect
        val ends = listOf(t.left, t.right, t.top, t.bottom)
        if (!g.placed || !look.moves) {
            g.edges.forEachIndexed { i, e -> e.snapTo(ends[i]) }
            g.placed = true
            return@LaunchedEffect
        }
        for (pair in listOf(0 to 1, 2 to 3)) {
            val forward = ends[pair.first] + ends[pair.second] > g.edges[pair.first].value + g.edges[pair.second].value
            launch { g.edges[pair.first].animateTo(ends[pair.first], look.spring(if (forward) 300f else 620f, 0.86f)) }
            launch { g.edges[pair.second].animateTo(ends[pair.second], look.spring(if (forward) 620f else 300f, 0.86f)) }
        }
    }
    val rim = if (look.glass) look.rim * 0.7f else 0f
    return onGloballyPositioned { g.host = it; g.measure() }.drawBehind {
        if (!g.placed || g.target == null) return@drawBehind
        val (l, r, t, b) = g.edges.map { it.value }
        val box = Size((r - l).coerceAtLeast(2f), (b - t).coerceAtLeast(2f))
        translate(l, t) { sized(box) { lit(if (look.glass && colour.alpha > 0.9f) colour.copy(alpha = 0.88f) else colour, rim, radius, dark || colour.alpha > 0.5f) } }
    }
}

/** Draws in a scope of another [size]. */
private inline fun androidx.compose.ui.graphics.drawscope.DrawScope.sized(size: Size, block: androidx.compose.ui.graphics.drawscope.DrawScope.() -> Unit) {
    val before = drawContext.size
    drawContext.size = size
    try { block() } finally { drawContext.size = before }
}
