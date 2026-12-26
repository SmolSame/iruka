package com.streamtube.app.ui.look

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.RuntimeShader
import android.graphics.Shader
import androidx.annotation.RequiresApi
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.abs
import kotlin.math.exp

/**
 * The film's light on the page around it (ambient mode), the same as on the computer. Now and then
 * a tiny copy of the picture is taken; the colours run on to it over a few frames and then rest.
 */
@Stable
class FilmLight {
    private val now = FloatArray(CELLS * 3)
    private val to = FloatArray(CELLS * 3)
    private val pixels = IntArray(CELLS)
    private val grid: Bitmap by lazy { Bitmap.createBitmap(COLUMNS, ROWS, Bitmap.Config.ARGB_8888) }
    private var turn by mutableIntStateOf(0)
    private val shader = if (DRAWS_GLASS) lightShader() else null
    private val brush = shader?.let { ShaderBrush(it) }

    /** Takes the colours of [picture] (COLUMNS × ROWS); null lets the light go out. */
    fun look(picture: Bitmap?) {
        if (picture == null) { to.fill(0f); return }
        picture.getPixels(pixels, 0, COLUMNS, 0, 0, COLUMNS, ROWS)
        for (i in 0 until CELLS) for (c in 0..2) to[i * 3 + c] = (pixels[i] shr (16 - 8 * c) and 0xFF) / 255f
    }

    /** Moves the light on by [dt] seconds; says whether it is still on its way. */
    fun flow(dt: Float, still: Boolean): Boolean {
        val share = if (still) 1f else 1f - exp(-dt / 0.3f)
        var left = 0f
        for (i in now.indices) {
            now[i] += (to[i] - now[i]) * share
            left = maxOf(left, abs(to[i] - now[i]))
        }
        if (left < 0.004f) to.copyInto(now)
        for (i in 0 until CELLS) pixels[i] = (0xFF shl 24) or (byte(i * 3) shl 16) or (byte(i * 3 + 1) shl 8) or byte(i * 3 + 2)
        grid.setPixels(pixels, 0, COLUMNS, 0, 0, COLUMNS, ROWS)
        turn++
        return left >= 0.004f
    }

    private fun byte(i: Int) = (now[i] * 255f + 0.5f).toInt().coerceIn(0, 255)

    /** Draws the light of a film lying at [film], as far as [reach] around it. */
    fun DrawScope.shine(film: Rect, reach: Float, dark: Boolean, much: Float) {
        val b = brush
        if (turn == 0 || much <= 0f || !DRAWS_GLASS || b == null) return
        setUp(shader!!, film, reach, if (dark) 0.62f * much else -0.85f * much)
        val area = film.inflate(reach)
        drawRect(b, Offset(area.left, area.top), area.size)
    }

    @RequiresApi(33)
    private fun setUp(s: RuntimeShader, film: Rect, reach: Float, strength: Float) {
        // a new one each time: the shader keeps a copy of the pixels it was made with
        s.setInputShader("cells", BitmapShader(grid.copy(Bitmap.Config.ARGB_8888, false), Shader.TileMode.CLAMP, Shader.TileMode.CLAMP).apply { filterMode = BitmapShader.FILTER_MODE_LINEAR })
        s.setFloatUniform("origin", film.left, film.top)
        s.setFloatUniform("film", film.width, film.height)
        s.setFloatUniform("reach", reach)
        s.setFloatUniform("strength", strength)
    }

    companion object {
        const val COLUMNS = 12
        const val ROWS = 8
        private const val CELLS = COLUMNS * ROWS

        /** Whether this Android can draw it. */
        val AVAILABLE = DRAWS_GLASS
    }
}

@RequiresApi(33)
private fun lightShader() = RuntimeShader(LIGHT)

// `film_light` of the desktop app's shaders.wgsl. The cubic surface through the cells takes four
// looks at the picture instead of sixteen: the graphics chip mixes neighbours by itself.
private const val LIGHT = """
uniform shader cells;
uniform float2 origin;
uniform float2 film;
uniform float reach;
uniform float strength;

float3 colour_at(float2 at) {
    float2 p = at * float2(12.0, 8.0) - 0.5;
    float2 cell = floor(p);
    float2 f = p - cell;
    float2 w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    float2 w1 = (4.0 - 3.0 * f * f * (2.0 - f)) / 6.0;
    float2 w3 = f * f * f / 6.0;
    float2 w2 = 1.0 - w0 - w1 - w3;
    float2 g0 = w0 + w1;
    float2 g1 = w2 + w3;
    float2 a = cell - 0.5 + w1 / g0;
    float2 b = cell + 1.5 + w3 / g1;
    float3 c = float3(cells.eval(a + float2(0.0)).rgb) * g0.x * g0.y;
    c += float3(cells.eval(float2(b.x, a.y)).rgb) * g1.x * g0.y;
    c += float3(cells.eval(float2(a.x, b.y)).rgb) * g0.x * g1.y;
    c += float3(cells.eval(b).rgb) * g1.x * g1.y;
    return c;
}

half4 main(float2 here) {
    float2 p = here - origin;
    float2 edge = clamp(p, float2(0.0), film);
    float2 away = p - edge;
    float gone = length(away);
    float inside = min(min(p.x, film.x - p.x), min(p.y, film.y - p.y));
    if (inside > 60.0) { return half4(0.0); }
    float far = gone / film.y;
    float3 near = colour_at(edge / film);
    float3 deep = colour_at(clamp((edge - away * 0.8) / film, float2(0.0), float2(1.0)));
    float3 colour = mix(near, deep, 0.75 * smoothstep(0.0, 0.45, far));
    colour = max(mix(float3(dot(colour, float3(0.2126, 0.7152, 0.0722))), colour, 1.3), float3(0.0));
    float fall = (0.62 * exp(-far * 3.2) + 0.38 * exp(-far * 9.0)) * (1.0 - smoothstep(0.25 * reach, reach, max(abs(away.x), abs(away.y))));
    float most = max(max(colour.r, colour.g), max(colour.b, 0.001));
    float least = min(colour.r, min(colour.g, colour.b));
    float grain = (fract(52.9829189 * fract(dot(here, float2(0.06711056, 0.00583715)))) - 0.5) / 255.0;
    float a;
    float3 c;
    if (strength > 0.0) {
        c = min(colour / most, float3(1.0));
        a = clamp(most * fall * strength + grain, 0.0, 1.0);
    } else {
        // on a pale page light can't be seen, its hue can; a dark or grey scene leaves it clean
        float3 hue = colour / most;
        float deepness = (most - least) / most;
        c = min(mix(hue, colour, 0.25), float3(1.0));
        a = clamp(fall * -strength * sqrt(most) * (0.25 + 0.75 * smoothstep(0.0, 0.5, deepness)) + grain, 0.0, 1.0);
    }
    return half4(half3(c * a), half(a));
}
"""
