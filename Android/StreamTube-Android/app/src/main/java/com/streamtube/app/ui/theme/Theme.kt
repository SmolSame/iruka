package com.streamtube.app.ui.theme

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import com.streamtube.app.R
import com.streamtube.app.data.prefs.AppSettings
import com.streamtube.app.ui.look.DeepSea
import com.streamtube.app.ui.look.LocalLook
import com.streamtube.app.ui.look.LocalPalette
import com.streamtube.app.ui.look.Look
import com.streamtube.app.ui.look.Palette
import com.streamtube.app.ui.look.PlainDark
import com.streamtube.app.ui.look.PlainLight
import com.streamtube.app.ui.look.Shallows
import com.streamtube.app.ui.look.inkOn
import com.streamtube.app.ui.look.mix
import com.streamtube.app.ui.look.themeOf
import com.streamtube.app.ui.look.wearing
import androidx.annotation.RequiresApi
import androidx.compose.runtime.remember
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation

/** Colours outside Material's scheme. */
@Immutable
data class ExtraColors(
    val isDark: Boolean,
    val textSecondary: Color,
    val chip: Color,
    val chipSelected: Color,
    val onChipSelected: Color,
    val divider: Color,
    val skeleton: Color,
    val badge: Color,
    val live: Color,
    val subscribe: Color,
    val onSubscribe: Color,
)

val LocalExtraColors = staticCompositionLocalOf {
    ExtraColors(true, Color.Gray, Color.DarkGray, Color.White, Color.Black, Color.DarkGray, Color.DarkGray, Color.Black, Color.Red, Color.White, Color.Black)
}

object StreamTubeTheme {
    val extra: ExtraColors @Composable get() = LocalExtraColors.current
}

/** Material's names for the colours of [p], for the parts of the interface that come from it. */
private fun schemeOf(p: Palette): ColorScheme {
    val base = if (p.dark) darkColorScheme() else lightColorScheme()
    fun over(c: Color, a: Float) = mix(p.bg, c, a)
    return base.copy(
        primary = p.accent, onPrimary = p.onAccent,
        primaryContainer = over(p.accent, if (p.dark) 0.26f else 0.18f), onPrimaryContainer = p.text,
        secondary = p.accent, onSecondary = p.onAccent,
        secondaryContainer = p.hover, onSecondaryContainer = p.text,
        tertiary = p.accent, onTertiary = p.onAccent,
        background = p.bg, onBackground = p.text,
        surface = p.bg, onSurface = p.text,
        surfaceVariant = p.surface, onSurfaceVariant = p.text2,
        surfaceTint = Color.Transparent,
        surfaceContainerLowest = p.bg, surfaceContainerLow = p.surface, surfaceContainer = p.surface,
        surfaceContainerHigh = p.surface2, surfaceContainerHighest = p.hover,
        inverseSurface = p.text, inverseOnSurface = p.bg, inversePrimary = p.accent,
        outline = p.text3, outlineVariant = p.border,
        error = if (p.dark) Color(0xFFFF7A7A) else Color(0xFFC62828), onError = if (p.dark) Color(0xFF101418) else Color.White,
        scrim = Color.Black,
    )
}

/** The colours of the wallpaper (Material You), as the theme the desktop app takes from Caelestia. */
@RequiresApi(Build.VERSION_CODES.S)
private fun wallpaperPalette(context: Context, dark: Boolean): Palette {
    val c = if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
    return Palette(
        dark, bg = c.surface, surface = c.surfaceContainer, surface2 = if (dark) c.surfaceContainerHigh else c.surfaceContainerLowest,
        hover = c.surfaceContainerHighest, border = c.outlineVariant, text = c.onSurface, text2 = c.onSurfaceVariant,
        text3 = c.outline, accent = c.primary, onAccent = c.onPrimary,
    )
}

/** The colours the "theme" and "accent" settings stand for. */
fun paletteOf(settings: AppSettings, systemDark: Boolean, context: Context): Palette {
    val base = when (settings.theme) {
        "dark" -> PlainDark.palette
        "light" -> PlainLight.palette
        "system" -> (if (systemDark) PlainDark else PlainLight).palette
        "wallpaper" -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) wallpaperPalette(context, systemDark) else (if (systemDark) DeepSea else Shallows).palette
        else -> (themeOf(settings.theme) ?: if (systemDark) DeepSea else Shallows).palette
    }
    return if (settings.accent == 0L) base else Color(settings.accent).let { base.copy(accent = it, onAccent = inkOn(it)) }
}

@OptIn(androidx.compose.ui.text.ExperimentalTextApi::class)
private fun inter(weight: FontWeight) = Font(R.font.inter, weight, variationSettings = FontVariation.Settings(weight, androidx.compose.ui.text.font.FontStyle.Normal))

/** The typeface of the desktop app. */
private val Inter = FontFamily(inter(FontWeight.Normal), inter(FontWeight.Medium), inter(FontWeight.SemiBold), inter(FontWeight.Bold))

private fun typography(family: FontFamily): Typography {
    fun style(size: Int, line: Int, weight: FontWeight = FontWeight.Normal, spacing: Float = 0f) =
        TextStyle(fontFamily = family, fontSize = size.sp, lineHeight = line.sp, fontWeight = weight, letterSpacing = spacing.sp)
    return Typography(
        displayLarge = style(52, 60), displayMedium = style(42, 50), displaySmall = style(34, 42),
        headlineLarge = style(28, 34, FontWeight.SemiBold, -0.4f),
        headlineMedium = style(24, 30, FontWeight.SemiBold, -0.3f),
        headlineSmall = style(20, 26, FontWeight.SemiBold, -0.2f),
        titleLarge = style(19, 25, FontWeight.SemiBold, -0.2f),
        titleMedium = style(16, 22, FontWeight.Medium, -0.1f),
        titleSmall = style(14, 20, FontWeight.Medium),
        bodyLarge = style(15, 22), bodyMedium = style(14, 20), bodySmall = style(12, 17),
        labelLarge = style(14, 20, FontWeight.Medium), labelMedium = style(12, 16, FontWeight.Medium), labelSmall = style(11, 14, FontWeight.Medium),
    )
}

private val InterTypography = typography(Inter)
private val SystemTypography = typography(FontFamily.Default)

private fun shapes(look: Look) = Shapes(
    extraSmall = RoundedCornerShape(look.corner(10f)),
    small = RoundedCornerShape(look.corner(10f)),
    medium = RoundedCornerShape(look.corner(14f)),
    large = RoundedCornerShape(look.corner(18f)),
    extraLarge = RoundedCornerShape(look.corner(26f)),
)

@Composable
fun isAppDark(settings: AppSettings): Boolean = when (settings.theme) {
    "dark" -> true
    "light" -> false
    else -> themeOf(settings.theme)?.dark ?: isSystemInDarkTheme()
}

// The platform's scrims behind the 3-button navigation bar. `enableEdgeToEdge()`
// picks them from the system theme; the app theme can differ.
private val NavBarLightScrim = 0x66FFFFFF
private val NavBarDarkScrim = 0x661B1B1B

@Composable
@Suppress("DEPRECATION")
fun StreamTubeTheme(settings: AppSettings, film: Color? = null, content: @Composable () -> Unit) = CompositionLocalProvider(LocalFilm provides film) {
    val dark = isAppDark(settings)
    // The app theme can differ from the system one (for example Dark in a light
    // system), so the status and navigation bar icons and the navigation bar scrim
    // have to follow the app.
    val view = LocalView.current
    if (!view.isInEditMode) {
        // Only when the theme changes: StatusBarOverVideo has the say after that.
        LaunchedEffect(view, dark) {
            val window = view.context.findActivity()?.window ?: return@LaunchedEffect
            // `enableEdgeToEdge()` in onCreate() follows the system theme. Follow the
            // app theme instead, so a dark app on a light system doesn't get a light
            // navigation bar scrim behind its light icons (and the reverse). The
            // gesture navigation bar ignores this colour and stays transparent.
            window.navigationBarColor = if (dark) NavBarDarkScrim else NavBarLightScrim
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                window.isNavigationBarContrastEnforced = false
            }
            val controller = WindowCompat.getInsetsController(window, view)
            controller.isAppearanceLightStatusBars = !dark
            controller.isAppearanceLightNavigationBars = !dark
        }
    }
    AppColors(settings, dark, content)
}

/** Dark colours whatever the app's theme is, for controls over a video. */
@Composable
fun OverVideoTheme(settings: AppSettings, active: Boolean = true, content: @Composable () -> Unit) {
    if (active) AppColors(settings, dark = true, content) else content()
}

/** Light status bar icons while something black is behind them: Shorts, or the open player. */
@Composable
fun StatusBarOverVideo(settings: AppSettings, overVideo: Boolean, navBarToo: Boolean) {
    val dark = isAppDark(settings)
    val view = LocalView.current
    if (view.isInEditMode) return
    LaunchedEffect(view, overVideo, navBarToo, dark) {
        val window = view.context.findActivity()?.window ?: return@LaunchedEffect
        @Suppress("DEPRECATION")
        window.navigationBarColor = if (dark || navBarToo) NavBarDarkScrim else NavBarLightScrim
        val controller = WindowCompat.getInsetsController(window, view)
        controller.isAppearanceLightStatusBars = !dark && !overVideo
        controller.isAppearanceLightNavigationBars = !dark && !navBarToo
    }
}

/** The colour of the video that is open, where the accent is to come from it. */
private val LocalFilm = androidx.compose.runtime.compositionLocalOf<Color?> { null }

@Composable
private fun AppColors(settings: AppSettings, dark: Boolean, content: @Composable () -> Unit) {
    val context = LocalContext.current
    val systemDark = isSystemInDarkTheme()
    // Over a video the colours are dark whatever the theme is.
    val film = LocalFilm.current
    val palette = remember(settings.theme, settings.accent, systemDark, dark, film) {
        val own = paletteOf(settings, systemDark, context)
        val fits = if (own.dark == dark) own
        else paletteOf(settings.copy(theme = if (settings.theme in listOf("wallpaper", "sea")) settings.theme else if (dark) "deep-sea" else "shallows"), dark, context)
        if (film == null) fits else fits.wearing(film)
    }
    val still = remember { android.provider.Settings.Global.getFloat(context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f }
    val look = remember(settings, still) { Look.of(settings, still) }
    val scheme = remember(palette) { schemeOf(palette) }
    val extra = remember(palette, look) {
        ExtraColors(
            isDark = palette.dark,
            textSecondary = palette.text2,
            chip = look.sheet(palette),
            chipSelected = palette.chosen,
            onChipSelected = palette.onChosen,
            divider = palette.text.copy(alpha = 0.09f),
            skeleton = palette.text.copy(alpha = if (palette.dark) 0.08f else 0.07f),
            badge = Color.Black.copy(alpha = 0.72f),
            live = Color(0xFFCC0000),
            subscribe = palette.chosen,
            onSubscribe = palette.onChosen,
        )
    }
    val shapes = remember(look.corners) { shapes(look) }
    CompositionLocalProvider(LocalExtraColors provides extra, LocalPalette provides palette, LocalLook provides look) {
        MaterialTheme(colorScheme = scheme, typography = if (settings.font == "system") SystemTypography else InterTypography, shapes = shapes) {
            // Screens draw straight onto the window background, so give plain text the
            // theme's on-surface colour instead of Compose's black default.
            CompositionLocalProvider(
                androidx.compose.material3.LocalContentColor provides scheme.onSurface,
                androidx.compose.material3.LocalTextStyle provides MaterialTheme.typography.bodyLarge,
                content = content,
            )
        }
    }
}

/** Compose wraps the activity in a theme context, so unwrap it for the window. */
private fun Context.findActivity(): Activity? {
    var context = this
    while (context is ContextWrapper) {
        if (context is Activity) return context
        context = context.baseContext
    }
    return null
}
