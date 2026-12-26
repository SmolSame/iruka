package com.streamtube.app.ui.look

import android.graphics.RenderEffect
import android.graphics.RuntimeShader
import android.graphics.Shader
import androidx.annotation.RequiresApi
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asComposeRenderEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.layout.positionOnScreen
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.toSize

/**
 * What lies below the glass of a page. Everything marked [behindGlass] is drawn as usual and is
 * there for the pieces of glass over it to bend; it must not hold those pieces itself.
 */
@Stable
class Backdrop(internal val layer: GraphicsLayer) {
    internal var at by mutableStateOf(Offset.Zero)
    internal var onScreen by mutableStateOf(Offset.Zero)
    internal var drawn by mutableStateOf(false)
}

val LocalBackdrop = staticCompositionLocalOf<Backdrop?> { null }

/** What menus, dialogs and sheets, which have windows of their own, open over. */
val LocalUnder = staticCompositionLocalOf<Backdrop?> { null }

/** The size of the window, for [Water]. */
val LocalWindow = staticCompositionLocalOf { IntSize.Zero }

@Composable
fun rememberBackdrop(): Backdrop {
    val layer = rememberGraphicsLayer()
    return remember(layer) { Backdrop(layer) }
}

fun Modifier.behindGlass(b: Backdrop): Modifier = if (!DRAWS_GLASS) this else this
    .onGloballyPositioned { b.at = it.positionInRoot(); b.onScreen = it.positionOnScreen() }
    .drawWithContent {
        b.layer.record { this@drawWithContent.drawContent() }
        b.drawn = true
        drawLayer(b.layer)
    }

/**
 * The ground of a floating piece of the interface: glass that bends, blurs and tints what lies
 * below it, lit from the upper left. The corners are [radius] round, at most half its height.
 */
@Composable
fun Modifier.glass(
    kind: Kind = Kind.Bar,
    radius: Dp = 100.dp,
    backdrop: Backdrop? = LocalBackdrop.current,
    shadow: Dp = if (kind == Kind.Panel) 14.dp else 5.dp,
    material: Glass? = Iruka.look.material(kind, Iruka.pal),
): Modifier {
    val p = Iruka.pal
    val shape = remember(radius) { RoundedCornerShape(radius) }
    val shade = Color(0xFF090C10)
    val lifted = if (shadow > 0.dp) shadow(shadow, shape, clip = false, ambientColor = shade.copy(alpha = if (p.dark) 0.9f else 0.45f), spotColor = shade.copy(alpha = if (p.dark) 0.9f else 0.4f)) else this
    if (material == null) {
        val ground = if (kind == Kind.Film) Color(0xE6121519) else p.surface2
        return lifted.drawBehind { plain(ground, if (kind == Kind.Film) Color.Transparent else p.border, radius) }
    }
    // nothing to blur: the tint has to keep words readable by itself
    // (a playing film can't be bent: its frames don't pass through here; it shines through as it is)
    val solid = when {
        !DRAWS_GLASS || backdrop != null -> material.tint
        kind == Kind.Film -> material.tint.copy(alpha = 0.72f - 0.34f * Iruka.look.clear)
        else -> material.tint.copy(alpha = 0.95f)
    }
    if (!DRAWS_GLASS || backdrop == null) return lifted.drawBehind { lit(solid, material.rim, radius, p.dark) }
    val apart = backdrop === LocalUnder.current
    val water = LocalWater.current
    val window = LocalWindow.current
    val lens = rememberLens()
    return lifted
        .onGloballyPositioned { lens.at = if (apart) it.positionOnScreen() else it.positionInRoot() }
        .drawBehind { with(lens) { drawOver(backdrop, if (apart) backdrop.onScreen else backdrop.at, material, radius, water, window.toSize()) } }
}

@Composable
internal fun rememberLens(): Lens {
    val layer = rememberGraphicsLayer()
    return remember(layer) { Lens(layer) }
}

/** One piece of glass: a copy of what lies below it, run through the shader. */
@Stable
class Lens internal constructor(private val layer: GraphicsLayer) {
    var at by mutableStateOf(Offset.Zero)
    private var shader: RuntimeShader? = null
    private var made: Any? = null

    fun DrawScope.drawOver(b: Backdrop, from: Offset, g: Glass, radius: Dp, water: Water?, window: Size) {
        if (!DRAWS_GLASS || size.width < 1f || size.height < 1f) return
        val r = radius.toPx().coerceAtMost(size.minDimension / 2)
        val key = listOf(size, g, r, density)
        if (made != key) {
            made = key
            layer.renderEffect = effect(g, r)
        }
        // a density of its own: this scope's is read from the scope that is being recorded, round and round
        layer.record(Density(density, fontScale), layoutDirection, IntSize(size.width.toInt(), size.height.toInt())) {
            if (water != null) with(water) { draw(at, window) }
            if (b.drawn) translate(from.x - at.x, from.y - at.y) { drawLayer(b.layer) }
        }
        drawLayer(layer)
    }

    @RequiresApi(33)
    private fun DrawScope.effect(g: Glass, r: Float): androidx.compose.ui.graphics.RenderEffect {
        val s = shader ?: RuntimeShader(GLASS).also { shader = it }
        // a line of light one pixel wide on a computer is a little less than a dp here
        val unit = density * 0.72f
        s.setFloatUniform("size", size.width, size.height)
        s.setFloatUniform("radius", r)
        s.setFloatUniform("unit", unit)
        // no edge wider than the corner it goes round, no lens stronger than the piece is high
        val band = g.band.toPx().coerceAtMost(r.coerceAtLeast(8.dp.toPx()))
        s.setFloatUniform("band", band.coerceAtLeast(1f))
        s.setFloatUniform("bend", g.bend.toPx().coerceAtMost(size.minDimension * 0.7f))
        s.setFloatUniform("rainbow", if (g.rainbow) 1f else 0f)
        s.setFloatUniform("rim", g.rim)
        s.setColorUniform("tint", g.tint.toArgb())
        val lens = RenderEffect.createRuntimeShaderEffect(s, "below")
        val blur = g.blur.toPx() * 0.8f
        val all = if (blur > 0.5f) RenderEffect.createChainEffect(lens, RenderEffect.createBlurEffect(blur, blur, Shader.TileMode.CLAMP)) else lens
        return all.asComposeRenderEffect()
    }
}

private fun DrawScope.plain(ground: Color, line: Color, radius: Dp) {
    val r = CornerRadius(radius.toPx().coerceAtMost(size.minDimension / 2))
    drawRoundRect(ground, cornerRadius = r)
    val w = 1.dp.toPx()
    if (line.alpha > 0f) drawRoundRect(line, Offset(w / 2, w / 2), Size(size.width - w, size.height - w), r, Stroke(w))
}

/** Glass with nothing but still water below: a tint and light on the edge do the same. */
internal fun DrawScope.lit(tint: Color, rim: Float, radius: Dp, dark: Boolean, much: Float = 1f) {
    val r = radius.toPx().coerceAtMost(size.minDimension / 2)
    drawRoundRect(tint, cornerRadius = CornerRadius(r), alpha = much)
    if (rim <= 0f) return
    val w = 1.dp.toPx()
    val at = Offset(w / 2, w / 2)
    val inner = Size(size.width - w, size.height - w)
    val round = CornerRadius((r - w / 2).coerceAtLeast(0f))
    // a fine line closes the shape on a pale page
    if (!dark) drawRoundRect(Color(0xFF0F222E), at, inner, round, Stroke(w), alpha = 0.10f * much)
    val light = Color.White
    drawRoundRect(
        Brush.linearGradient(
            0f to light.copy(alpha = 0.95f * rim), 0.28f to light.copy(alpha = 0.3f * rim),
            0.7f to light.copy(alpha = 0.2f * rim), 1f to light.copy(alpha = 0.6f * rim),
            // the light comes from the upper left, more from above than from the side
            start = Offset(size.width * 0.3f, 0f), end = Offset(size.width * 0.7f, size.height),
        ),
        at, inner, round, style = Stroke(w), alpha = much,
    )
}

/** The ground of a box or a button in the page. [lit] makes it a little more solid. */
@Composable
fun Modifier.slab(radius: Dp = Iruka.look.corner(18f), more: Float = 0f): Modifier {
    val p = Iruka.pal
    val look = Iruka.look
    val tint = look.sheet(p, more)
    val rim = if (look.glass) look.rim * (if (p.dark) 0.42f else 0.95f) else 0f
    return drawBehind { lit(tint, rim, radius, p.dark) }
}

/** Glass in a strong colour, for a chosen or important thing. */
@Composable
fun Modifier.tinted(colour: Color, radius: Dp = 100.dp): Modifier {
    val look = Iruka.look
    val p = Iruka.pal
    val rim = if (look.glass) look.rim * 0.7f else 0f
    return drawBehind { lit(if (look.glass) colour.copy(alpha = colour.alpha * 0.88f) else colour, rim, radius, true.takeIf { p.dark } ?: true) }
}

/** A page's content with pieces of glass over it. */
@Composable
fun GlassPage(modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit, over: @Composable BoxScope.() -> Unit) {
    val backdrop = rememberBackdrop()
    Box(modifier) {
        Box(Modifier.matchParentSize().behindGlass(backdrop), content = content)
        androidx.compose.runtime.CompositionLocalProvider(LocalBackdrop provides backdrop) { over() }
    }
}

// `fs_glass` of the desktop app's shaders.wgsl; the blur is done before by the system.
private const val GLASS = """
uniform shader below;
uniform float2 size;
uniform float radius;
uniform float unit;
uniform float band;
uniform float bend;
uniform float rainbow;
uniform float rim;
layout(color) uniform half4 tint;

float light(float3 c) { return dot(c, float3(0.2126, 0.7152, 0.0722)); }

float3 look(float2 at) {
    half4 c = below.eval(clamp(at, float2(0.5), size - 0.5));
    return float3(c.rgb) / max(float(c.a), 0.004);
}

half4 main(float2 at) {
    float2 half_size = size * 0.5;
    float2 from_center = at - half_size;
    float2 to_corner = abs(from_center) - half_size + radius;
    float inside = -(length(max(to_corner, float2(0.0))) + min(max(to_corner.x, to_corner.y), 0.0) - radius);
    float coverage = clamp(0.5 + inside, 0.0, 1.0);
    if (coverage <= 0.0) { return half4(0.0); }

    float2 side = float2(from_center.x >= 0.0 ? 1.0 : -1.0, from_center.y >= 0.0 ? 1.0 : -1.0);
    float2 facing = float2(0.0);
    if (to_corner.x > 0.0 && to_corner.y > 0.0) { facing = normalize(to_corner) * side; }
    else if (to_corner.x > to_corner.y) { facing.x = side.x; }
    else { facing.y = side.y; }

    float rest = 1.0 - clamp(inside / band, 0.0, 1.0);
    float steep = 1.0 - sqrt(max(0.0, 1.0 - rest * rest));
    float most = 14.0 * unit;
    float2 lean = facing * steep * bend + clamp(from_center * 0.07, float2(-most), float2(most)) * min(1.0, bend / (24.0 * unit));
    float3 color;
    if (rainbow > 0.0 && steep * bend > 0.5) {
        color.r = look(at - lean * 0.78).r;
        color.g = look(at - lean).g;
        color.b = look(at - lean * 1.22).b;
    } else {
        color = look(at - lean);
    }
    color = clamp(mix(float3(light(color)), color, 1.25), 0.0, 1.0);
    float3 ink = float3(tint.rgb);
    float cover = float(tint.a);
    float brightness = light(color);
    bool pale = light(ink) > 0.5;
    float help = min(1.0, cover * 6.0);
    color = pale ? clamp(color + 0.46 * help * (1.0 - brightness), 0.0, 1.0) : color * (1.0 - 0.5 * help * brightness);
    color = mix(color, ink, cover);

    float deep = inside / unit;
    float lit = dot(facing, float2(-0.55, -0.835));
    float line = 1.0 - smoothstep(0.7, 1.9, deep);
    float glint = pow(abs(lit), 6.0) * (lit > 0.0 ? 0.6 : 0.35) * smoothstep(1.4, 2.6, deep) * (1.0 - smoothstep(2.6, 5.0, deep));
    float glow = line * (0.28 + 0.72 * pow(abs(lit), 1.6) * (lit > 0.0 ? 1.0 : 0.7)) + 0.24 * rest * rest * max(lit, 0.0) + glint;
    float shade = 0.2 * rest * rest * max(-lit, 0.0) + (pale ? 0.2 : 0.0) * (1.0 - smoothstep(0.3, 1.3, deep));
    color = mix(color * (1.0 - shade * rim), float3(1.0), clamp(glow * rim, 0.0, 1.0));
    return half4(half3(color * coverage), half(coverage));
}
"""
