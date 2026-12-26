package com.streamtube.app.ui.look

import android.graphics.RuntimeShader
import androidx.annotation.RequiresApi
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.toArgb

/**
 * The page's ground: its colour, and in it light from above, pools of the accent and the colour
 * next to it, and three swells. It is one picture as large as the window, so that a piece of
 * glass anywhere can draw the part that lies below it. It moves only along with the page.
 */
@Stable
class Water(private val p: Palette, private val look: Look) {
    /** How far the page is scrolled: the water goes along a little. */
    var scrolled by mutableFloatStateOf(0f)

    private val strength = look.wash * if (p.dark) 0.4f else 0.42f
    private val second = p.accent.turned(0.13f)
    private val shader = if (DRAWS_GLASS && look.wash > 0f) waterShader() else null
    private val brush = shader?.let { ShaderBrush(it) }

    /** Draws the part of the water that starts at [at] and is as large as this scope. */
    fun DrawScope.draw(at: Offset, window: Size, area: Size = size) {
        drawRect(p.bg, size = area)
        if (strength <= 0f || window.height <= 0f) return
        val b = brush
        if (DRAWS_GLASS && b != null) {
            setUp(shader!!, window, at, if (look.lively) scrolled / density * 0.0035f else 0f)
            drawRect(b, size = area)
        } else translate(-at.x, -at.y) {
            drawRect(Brush.verticalGradient(0f to p.accent.copy(alpha = strength * 0.5f), 0.8f to p.accent.copy(alpha = 0f), endY = window.height), size = window)
            fun pool(colour: Color, x: Float, y: Float, much: Float) = Offset(x * window.width, y * window.height).let { c ->
                val r = window.height * 0.5f
                drawCircle(Brush.radialGradient(0f to colour.copy(alpha = strength * much), 1f to colour.copy(alpha = 0f), center = c, radius = r), r, c)
            }
            pool(p.accent, 0.08f, 0.85f, 0.4f)
            pool(second, 0.88f, 0.16f, 0.6f)
            pool(second, 0.52f, 1.06f, 0.5f)
        }
    }

    @RequiresApi(33)
    private fun setUp(s: RuntimeShader, window: Size, at: Offset, phase: Float) {
        s.setFloatUniform("size", window.width, window.height)
        s.setFloatUniform("from", at.x, at.y)
        s.setFloatUniform("strength", strength)
        s.setFloatUniform("phase", phase)
        s.setColorUniform("color0", p.accent.toArgb())
        s.setColorUniform("color1", second.toArgb())
    }
}

@RequiresApi(33)
private fun waterShader() = RuntimeShader(WATER)

/** The colour [turn] of a full circle further on the colour wheel. */
internal fun Color.turned(turn: Float): Color {
    val hsv = FloatArray(3)
    android.graphics.Color.colorToHSV(toArgb(), hsv)
    hsv[0] = (hsv[0] + 360f * turn) % 360f
    return Color(android.graphics.Color.HSVToColor(hsv))
}

val LocalWater = staticCompositionLocalOf<Water?> { null }

@Composable
fun rememberWater(p: Palette, look: Look): Water = remember(p, look) { Water(p, look) }

/** Lays the water behind the whole window. */
fun Modifier.water(water: Water): Modifier = drawBehind { with(water) { draw(Offset.Zero, size) } }

// The same picture as `water` in the desktop app's shaders.wgsl.
private const val WATER = """
uniform float2 size;
uniform float2 from;
uniform float strength;
uniform float phase;
layout(color) uniform half4 color0;
layout(color) uniform half4 color1;

float pool(float2 at, float2 center, float radius) {
    float2 away = (at - center) / radius;
    return exp(-dot(away, away));
}

half4 main(float2 here) {
    float2 at = here + from;
    float2 p = at / size.y;
    float wide = size.x / size.y;
    float first = 0.55 * (1.0 - smoothstep(0.0, 0.8, p.y)) + 0.5 * pool(p, float2(0.08 * wide, 0.85), 0.5);
    float second = 0.75 * pool(p, float2(0.88 * wide, 0.16), 0.5) + 0.6 * pool(p, float2(0.52 * wide, 1.06), 0.45);
    for (int i = 0; i < 3; i++) {
        float n = float(i);
        float crest = 0.42 + 0.2 * n + (0.034 - 0.006 * n) * sin(p.x * (3.4 + 1.1 * n) * 2.0 + n * 2.1 + phase * (0.6 + 0.5 * n));
        float below = (p.y - crest) * size.y;
        first += smoothstep(-0.7, 0.7, below) * exp(-max(below, 0.0) / (0.22 * size.y)) * 0.2;
        first += exp(-abs(below) / 1.6) * 0.12;
    }
    float all = first + second;
    float grain = (fract(52.9829189 * fract(dot(at, float2(0.06711056, 0.00583715)))) - 0.5) / 255.0;
    float a = clamp(strength * all + grain * strength, 0.0, 1.0);
    float3 c = (float3(color0.rgb) * first + float3(color1.rgb) * second) / max(all, 0.001);
    return half4(half3(c * a), half(a));
}
"""
