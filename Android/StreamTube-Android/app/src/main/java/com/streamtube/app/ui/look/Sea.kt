package com.streamtube.app.ui.look

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.scale
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.exp
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tanh

/**
 * Iruka's seek bar, the same water as on the computer (src/player/sea.rs): the line is the surface.
 * Something swims just under it at the playhead: it swells the line where it is, pushes water up in
 * front when the position jumps and leaves a trough behind. Ripples, the echo off both ends and the
 * calming down all come out of one wave equation; none of it is a canned animation.
 *
 * It runs in fixed steps, and only while something moves. Lengths are in dp.
 */
class Sea {
    class Input(
        /** the position, 0 to 1 */
        val frac: Float,
        /** the finger over the line, 0 to 1 */
        val touch: Float? = null,
        val playing: Boolean = false,
        /** off draws the same line without any water in it */
        val waves: Boolean = true,
    )

    enum class Motion {
        /** nothing moves: no redraw needed */
        Still,
        /** the slow swell of a playing video */
        Calm,
        /** follows the finger or a seek: every frame counts */
        Lively,
    }

    internal class Spring(var at: Float = 0f, var speed: Float = 0f) {
        fun step(to: Float, stiffness: Float, damping: Float) {
            speed += (stiffness * stiffness * (to - at) - 2f * damping * stiffness * speed) * H
            at += speed * H
        }

        fun rest(to: Float) { at = to; speed = 0f }
        fun resting(to: Float) = abs(at - to) < 0.01f && abs(speed) < 0.05f
    }

    private var width = 0f
    internal var y = FloatArray(0)
    internal var v = FloatArray(0)
    /** the swimmer, along the line */
    internal val head = Spring()
    private var to = 0f
    private val press = Spring()
    /** where the finger is, how much the line answers to it, how much it plays */
    private var pointer = 0f
    private var hot = 0f
    private var run = 0f
    private var clock = 0f
    private var leftOver = 0f
    private var input = Input(0f)

    /** Moves on by [dt] seconds. A line that wasn't there ([shown] off) just takes over the position. */
    fun advance(dt: Float, now: Input, wide: Float, shown: Boolean = true) {
        val resized = abs(wide - width) > 0.5f
        if (resized) {
            width = max(wide, 0f)
            val n = if (width > 0f) ceil(width / DX).toInt() + 1 else 0
            y = FloatArray(n)
            v = FloatArray(n)
        }
        to = now.frac.coerceIn(0f, 1f) * width
        val touch = now.touch?.let { it.coerceIn(0f, 1f) * width }
        if (touch != null && input.touch == null && hot < 0.05f) pointer = touch
        input = now
        if (resized || !shown || !now.waves || y.size < 3) {
            y.fill(0f); v.fill(0f)
            head.rest(to)
            press.rest(0f)
            run = if (now.playing && now.waves) 1f else 0f
            hot = if (touch != null) 1f else 0f
            if (touch != null) pointer = touch
            leftOver = 0f
            return
        }
        // a stalled frame doesn't have to be caught up with
        leftOver = min(leftOver + dt, 0.05f)
        while (leftOver >= H) { step(touch); leftOver -= H }
    }

    private fun step(touch: Float?) {
        val down = touch != null
        // the head is a spring too, so a second seek in mid-flight just bends its way
        if (down) head.step(to, 34f, 0.95f) else head.step(to, 13.5f, 0.76f)
        press.step(if (down) 1f else 0f, if (down) 30f else 17f, if (down) 0.9f else 0.42f)
        hot += ((if (down) 1f else 0f) - hot) * H * 11f
        run += ((if (input.playing) 1f else 0f) - run) * H * 5f
        if (touch != null) pointer += (touch - pointer) * H * 34f
        clock += H * (0.25f + 0.75f * run)

        val n = y.size
        for (i in 1 until n - 1) {
            v[i] += (PULL * (y[i - 1] + y[i + 1] - 2f * y[i]) - 90f * y[i] - (3.4f + abs(v[i]) * 0.004f) * v[i]) * H
        }
        // pushed up in front of the head and pulled down behind it, by its speed
        val speed = head.speed.coerceIn(-2600f, 2600f)
        val reach = 15f + abs(speed) * 0.006f
        val first = max((head.at - reach * 4f) / DX, 1f).toInt()
        val last = ceil((head.at + reach * 4f) / DX).coerceIn(0f, (n - 2).toFloat()).toInt()
        for (i in first..last) {
            val d = (i * DX - head.at) / reach
            val g = exp(-d * d)
            v[i] += (-speed * 15f * d * g + if (down) 2600f * g * press.at else 0f) * H
        }
        for (i in 1 until n - 1) y[i] += v[i] * H
    }

    val motion: Motion get() {
        if (!input.waves || width <= 0f) return Motion.Still
        val down = input.touch != null
        var height = 0f
        var speed = 0f
        for (i in y.indices) { height = max(height, abs(y[i])); speed = max(speed, abs(v[i])) }
        if (down || hot > 0.02f || abs(to - head.at) > 6f || abs(head.speed) > 60f || height > 0.5f || speed > 30f) return Motion.Lively
        val settled = height < 0.05f && speed < 2f && run < 0.01f && abs(to - head.at) < 0.2f && press.resting(0f)
        return if (settled) Motion.Still else Motion.Calm
    }

    private fun surface(x: Float): Float {
        val f = (x / DX).coerceIn(0f, y.size - 1.001f)
        val i = f.toInt()
        val k = f - i
        return y[i] * (1f - k) + y[i + 1] * k
    }

    private inner class Body {
        private val speed = abs(head.speed)
        private val round = 5.9f + 3.9f * press.at
        val dir = if (head.speed < 0f) -1f else 1f
        // round at rest, long and flat at speed
        val tall = (4.1f + 1.7f * press.at) / (1f + speed * 0.0013f)
        val front = round * (1f + speed * 0.0009f)
        val back = round * (1f + speed * 0.0052f)
        val skirt = min(speed / 700f, 1f).pow(2)
    }

    /** What the line shows besides the water. Positions are 0 to 1. */
    class Look(
        val accent: Color,
        val ink: Color,
        val chapters: List<Float> = emptyList(),
        val loaded: Float = 0f,
        /** coloured stretches: SponsorBlock */
        val marks: List<Triple<Float, Float, Color>> = emptyList(),
        val points: List<Pair<Float, Color>> = emptyList(),
    )

    private class Column(val x: Float, val y: Float, val half: Float)

    /** Draws the line with its still surface at [level] dp from the top. */
    fun DrawScope.paint(look: Look, level: Float) {
        val w = width
        if (y.size < 3) return
        val body = Body()
        val p = head.at
        val line = ArrayList<Column>()
        val played = ArrayList<Column>()
        for (x in columns(w, p)) {
            val d = x - p
            val side = if (d * body.dir > 0f) body.front else body.back
            val e2 = (d / side).pow(2)
            val swell = body.tall * max(sqrt(max(1f - e2, 0f)), 0.62f * exp(-e2 * 0.62f) * if (d > 0f) body.skirt else 1f)
            // the played part breathes a little; flat at the start and under the head
            val c = min(x / 70f, (p - x) / 60f).coerceIn(0f, 1f)
            val calm = sin(x * 0.105f - clock * 4.4f) * 1.55f * run * c * c * (3f - 2f * c) * (1f - 0.6f * hot)
            val ends = sqrt((min(x, w - x) / 1.6f + 0.02f).coerceIn(0f, 1f))
            val half = (1.6f + 0.35f * hot + swell) * ends
            val at = 12f * tanh(surface(x) / 12f) + calm + level
            val ahead = max((x - p) / body.front, 0f)
            val round = sqrt(max(1f - ahead * ahead, 0f))
            line += Column(x, at, half - swell * ends * (1f - body.skirt))
            played += Column(x, at, half * (round + (1f - round) * body.skirt))
        }
        val cut = (p + body.front + 0.1f + 1.4f * body.skirt).coerceIn(0f, w)
        val gaps = look.chapters.map { it * w }.filter { it > 2f && it < w - 2f && (it < p - body.back - 3f || it > p + body.front + 3f) }
        scale(density, density, Offset.Zero) {
            fun strip(on: List<Column>, from: Float, to: Float, brush: Brush, alpha: Float = 1f) {
                var a = from
                for (gap in gaps) {
                    if (gap + 1.2f <= from || gap - 1.2f >= to) continue
                    piece(on, a, gap - 1.2f, brush, alpha)
                    a = max(a, gap + 1.2f)
                }
                piece(on, a, to, brush, alpha)
            }
            // the water ahead begins under the round front, not beside it
            val ahead = p.coerceIn(0f, w)
            val loaded = (look.loaded * w).coerceIn(ahead, w)
            strip(line, ahead, loaded, SolidColor(look.ink), 0.34f)
            strip(line, loaded, w, SolidColor(look.ink), 0.22f)
            for ((from, to, colour) in look.marks) strip(line, max(from * w, ahead), to * w, SolidColor(colour))
            strip(played, 0f, cut, Brush.horizontalGradient(listOf(look.accent.copy(alpha = 0.62f), look.accent), 0f, max(cut, 1f)))
            for ((from, to, colour) in look.marks) strip(played, from * w, min(to * w, p), SolidColor(colour), 0.65f)
            for ((at, colour) in look.points) drawRoundRect(colour, Offset(at * w - 1f, level - 6f), androidx.compose.ui.geometry.Size(2f, 12f), androidx.compose.ui.geometry.CornerRadius(1f))
        }
    }

    private fun DrawScope.piece(line: List<Column>, from: Float, to: Float, brush: Brush, alpha: Float) {
        if (to - from < 0.05f) return
        val run = ArrayList<Column>(line.size + 2)
        run += between(line, from)
        for (c in line) if (c.x > from && c.x < to) run += c
        run += between(line, to)
        val path = Path()
        run.forEachIndexed { i, c -> if (i == 0) path.moveTo(c.x, c.y - c.half) else path.lineTo(c.x, c.y - c.half) }
        for (i in run.indices.reversed()) path.lineTo(run[i].x, run[i].y + run[i].half)
        path.close()
        drawPath(path, brush, alpha)
    }

    companion object {
        /** Distance between two points of the water. */
        private const val DX = 4f
        /** Seconds a step of the simulation takes. */
        private const val H = 1f / 240f
        private const val PULL = (560f / DX) * (560f / DX)

        /** Where the line is measured: on the water's own points, close together at the swell and the ends. */
        private fun columns(w: Float, head: Float): FloatArray {
            val xs = ArrayList<Float>((w / DX).toInt() + 80)
            for (x in floatArrayOf(0f, 0.15f, 0.4f, 0.8f, 1.6f)) { xs += min(x, w); xs += max(w - x, 0f) }
            var x = DX
            while (x < w) { xs += x; x += DX }
            x = max(head - 26f, 0f)
            while (x <= min(head + 26f, w)) { xs += x; x += 0.6f }
            xs.sort()
            return xs.toFloatArray()
        }

        private fun between(line: List<Column>, x: Float): Column {
            var i = line.binarySearchBy(x) { it.x }
            if (i < 0) i = -i - 1
            i = i.coerceIn(1, line.size - 1)
            val a = line[i - 1]
            val b = line[i]
            val k = if (b.x > a.x) ((x - a.x) / (b.x - a.x)).coerceIn(0f, 1f) else 0f
            return Column(x, a.y + (b.y - a.y) * k, a.half + (b.half - a.half) * k)
        }
    }
}
