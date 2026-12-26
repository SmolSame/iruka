package com.streamtube.app.ui.look

import android.os.Build
import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.streamtube.app.data.prefs.AppSettings

/** Whether this Android can bend what lies below a piece of glass (runtime shaders came with 13). */
val DRAWS_GLASS = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU

/** Where a piece of glass is used: how much must be readable on it. */
enum class Kind {
    /** the bars that float over a page: icons and a few words */
    Bar,
    /** menus, sheets and dialogs: text */
    Panel,
    /** the controls over a film, always dark */
    Film,
}

/** What a piece of glass is made of. */
@Immutable
data class Glass(
    val tint: Color,
    /** light on the edge, 0 to 1 */
    val rim: Float,
    val bend: Dp,
    val band: Dp,
    val blur: Dp,
    val rainbow: Boolean,
)

/** The look the user has chosen: glass, water, corners and motion. */
@Immutable
data class Look(
    val glass: Boolean = true,
    val clear: Float = 0.7f,
    val blur: Float = 6f,
    val bend: Float = 0.65f,
    val rim: Float = 0.75f,
    val rainbow: Boolean = false,
    val wash: Float = 0.35f,
    val motion: String = "full",
    val waterBar: Boolean = true,
    val corners: Int = 12,
) {
    /** Things move at all. */
    val moves: Boolean get() = motion != "off"
    /** Things swing and splash. */
    val lively: Boolean get() = motion == "full"

    /** A corner of the interface, scaled by the "Corners" setting (12 is the usual). */
    fun corner(usual: Float): Dp = (usual * (corners / 12f).coerceIn(0f, 1.6f)).dp

    /** The glass for [kind], or null when it is drawn as a plain surface. */
    fun material(kind: Kind, p: Palette): Glass? {
        if (!glass) return null
        fun between(a: Float, b: Float) = a + (b - a) * clear
        val (tint, blur) = when (kind) {
            // never quite sharp: words that pass below a bar would mix with its own
            Kind.Bar -> p.surface2.copy(alpha = between(0.9f, 0.16f)) to blur.coerceAtLeast(2.6f)
            // words over words can't be read, however clear the rest is
            Kind.Panel -> p.surface2.copy(alpha = between(0.94f, 0.58f)) to blur.coerceAtLeast(10f)
            Kind.Film -> Color(0xFF0E1215).copy(alpha = between(0.8f, 0.2f)) to blur
        }
        return Glass(
            // without a shader there is no blur below: more of the tint keeps words readable
            tint = if (DRAWS_GLASS) tint else tint.copy(alpha = if (kind == Kind.Film) 0.62f else 0.94f),
            rim = rim * if (p.dark || kind == Kind.Film) 0.6f else 0.95f,
            bend = (bend * 54).dp, band = 22.dp, blur = blur.dp, rainbow = rainbow,
        )
    }

    /** The colour of glass that lies in the page, with nothing but water below it. */
    fun sheet(p: Palette, lit: Float = 0f): Color = when {
        !glass -> if (p.dark) p.surface.copy(alpha = 0.72f + lit) else p.surface.copy(alpha = 0.8f)
        p.dark -> p.hover.copy(alpha = (0.85f - 0.5f * clear + lit).coerceAtMost(0.95f))
        else -> mix(p.surface2, Color.White, 0.6f).copy(alpha = (0.85f - 0.45f * clear + lit).coerceAtMost(0.95f))
    }

    /** For the things that go from one place to another. */
    fun <T> glide(ms: Int = 360): AnimationSpec<T> = if (moves) tween(if (lively) ms else ms * 3 / 5, easing = GlideEasing) else snap()

    fun <T> spring(stiffness: Float, damping: Float): androidx.compose.animation.core.FiniteAnimationSpec<T> =
        if (moves) spring(dampingRatio = if (lively) damping else 1f, stiffness = stiffness) else snap()

    companion object {
        fun of(s: AppSettings, systemStill: Boolean) = Look(
            glass = s.glass,
            clear = share(s.glassClear), blur = s.glassBlur.coerceIn(0, 24).toFloat(), bend = share(s.glassBend), rim = share(s.glassRim),
            rainbow = s.glassRainbow, wash = share(s.wash), motion = if (systemStill) "off" else s.motion, waterBar = s.waterBar, corners = s.corners.coerceIn(0, 24),
        )

        private fun share(v: Int) = v.coerceIn(0, 100) / 100f
    }
}

/** From rest to rest, quick to start and soft to land. */
private val GlideEasing = androidx.compose.animation.core.Easing { t ->
    fun way(t: Float) = 1f - (1f + 7.5f * t) * kotlin.math.exp(-7.5f * t)
    (way(t) / way(1f)).coerceIn(0f, 1f)
}

val LocalLook = staticCompositionLocalOf { Look() }

/** The look and colours in use, short to write. */
object Iruka {
    val look: Look @Composable @ReadOnlyComposable get() = LocalLook.current
    val pal: Palette @Composable @ReadOnlyComposable get() = LocalPalette.current
}
