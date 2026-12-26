package com.streamtube.app.ui.look

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance

/** The colours everything is drawn in, named as in the app for the computer. */
@Immutable
data class Palette(
    val dark: Boolean,
    val bg: Color,
    val surface: Color,
    val surface2: Color,
    val hover: Color,
    val border: Color,
    val text: Color,
    val text2: Color,
    val text3: Color,
    val accent: Color,
    val onAccent: Color = inkOn(accent),
) {
    /** The chosen one of a row of chips stands out in the colour of the words. */
    val chosen: Color get() = text
    val onChosen: Color get() = bg.copy(alpha = 1f)
}

/** Black or white, whichever reads better on [colour]. */
fun inkOn(colour: Color): Color = if (colour.luminance() > 0.36f) Color(0xFF101418) else Color.White

fun mix(a: Color, b: Color, t: Float): Color = Color(
    a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t, a.alpha + (b.alpha - a.alpha) * t,
)

class Theme internal constructor(
    /** the value of the "theme" setting */
    val id: String,
    val name: String,
    val dark: Boolean,
    bg: Int, surface: Int, surface2: Int, hover: Int, border: Int, text: Int, text2: Int, text3: Int, accent: Int,
) {
    val palette = Palette(dark, c(bg), c(surface), c(surface2), c(hover), c(border), c(text), c(text2), c(text3), c(accent))

    private fun c(v: Int) = Color(0xFF000000.toInt() or v)
}

val PlainDark = Theme("dark", "Dark", true, 0x0F0F0F, 0x212121, 0x282828, 0x3A3A3A, 0x303030, 0xF1F1F1, 0xAAAAAA, 0x717171, 0x3EA6FF)
val PlainLight = Theme("light", "Light", false, 0xFFFFFF, 0xF2F2F2, 0xFFFFFF, 0xE5E5E5, 0xE0E0E0, 0x0F0F0F, 0x606060, 0x909090, 0x1A76E8)

/** The colour themes of the app for the computer (its src/ui/themes.rs). */
val THEMES = listOf(
    Theme("deep-sea", "Deep sea", true, 0x0A1420, 0x122131, 0x18293B, 0x22394F, 0x1F3447, 0xE6F0F7, 0x9DB4C6, 0x668097, 0x56C2F5),
    Theme("shallows", "Shallows", false, 0xF2F8FB, 0xE3EEF4, 0xFFFFFF, 0xD3E3EC, 0xCCDEE8, 0x0F222E, 0x48616F, 0x7C94A2, 0x0B7FA8),
    Theme("black", "Pure black", true, 0x000000, 0x111111, 0x181818, 0x2A2A2A, 0x232323, 0xF2F2F2, 0xA8A8A8, 0x6E6E6E, 0x3EA6FF),
    Theme("catppuccin-latte", "Catppuccin Latte", false, 0xEFF1F5, 0xE3E6EC, 0xFAFBFC, 0xD3D7E0, 0xCCD0DA, 0x4C4F69, 0x6C6F85, 0x9094A6, 0x8839EF),
    Theme("catppuccin-mocha", "Catppuccin Mocha", true, 0x1E1E2E, 0x282839, 0x313244, 0x45475A, 0x3A3B50, 0xCDD6F4, 0xA6ADC8, 0x7F849C, 0xCBA6F7),
    Theme("rose-pine", "Rosé Pine", true, 0x191724, 0x211F30, 0x26233A, 0x3A3650, 0x312E45, 0xE0DEF4, 0xA39FBD, 0x6E6A86, 0xEBBCBA),
    Theme("rose-pine-dawn", "Rosé Pine Dawn", false, 0xFAF4ED, 0xF2E9E1, 0xFFFAF3, 0xE6DCD3, 0xDFD6CF, 0x575279, 0x6C6886, 0x9893A5, 0xB4637A),
    Theme("tokyo-night", "Tokyo Night", true, 0x1A1B26, 0x222433, 0x292E42, 0x3B4261, 0x30354C, 0xC0CAF5, 0xA0A8CD, 0x656D92, 0x7AA2F7),
    Theme("nord", "Nord", true, 0x2E3440, 0x363D4B, 0x3F4758, 0x4C566A, 0x465063, 0xECEFF4, 0xC3CAD8, 0x8A94A8, 0x88C0D0),
    Theme("gruvbox", "Gruvbox", true, 0x282828, 0x32302F, 0x3C3836, 0x504945, 0x46403C, 0xEBDBB2, 0xBDAE93, 0x8B7D6E, 0xFABD2F),
    Theme("everforest", "Everforest", true, 0x2D353B, 0x343F44, 0x3D484D, 0x4F585E, 0x475258, 0xE0D5BC, 0xB4BFB0, 0x859289, 0xA7C080),
    Theme("kanagawa", "Kanagawa", true, 0x1F1F28, 0x272732, 0x2F2F3D, 0x43435A, 0x363646, 0xDCD7BA, 0xB5AE92, 0x7F7C70, 0x7E9CD8),
    Theme("dracula", "Dracula", true, 0x282A36, 0x313341, 0x3A3C4E, 0x4A4D63, 0x434659, 0xF8F8F2, 0xBCC0D4, 0x7C86AD, 0xBD93F9),
    Theme("sakura", "Sakura", false, 0xFDF5F7, 0xF8E8ED, 0xFFFFFF, 0xF1D7DF, 0xEBCFD8, 0x3D2530, 0x7D5A68, 0xA58794, 0xCF3F74),
)

fun themeOf(id: String): Theme? = THEMES.find { it.id == id }

val DeepSea = THEMES.first { it.id == "deep-sea" }
val Shallows = THEMES.first { it.id == "shallows" }

val LocalPalette = staticCompositionLocalOf { DeepSea.palette }
