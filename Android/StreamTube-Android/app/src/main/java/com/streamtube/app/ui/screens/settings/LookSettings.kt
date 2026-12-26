package com.streamtube.app.ui.screens.settings

import android.os.Build
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.streamtube.app.data.prefs.AppSettings
import com.streamtube.app.data.prefs.K
import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.components.pressable
import com.streamtube.app.ui.icons.Lucide
import com.streamtube.app.ui.look.DRAWS_GLASS
import com.streamtube.app.ui.look.Iruka
import com.streamtube.app.ui.look.THEMES
import com.streamtube.app.ui.theme.paletteOf
import kotlinx.coroutines.launch

/** Clearness, blur, bending and light of the named glasses, the same as on the desktop. */
internal val GLASSES get() = listOf(tr("Crystal") to listOf(100, 0, 75, 85), tr("Balanced") to listOf(70, 6, 65, 75), tr("Frosted") to listOf(45, 20, 40, 55))

private val ACCENTS = listOf(
    0L to tr("The theme's own"), 0xFF1A76E8 to "Iruka", 0xFF3EA6FF to tr("Blue"), 0xFF00BFA5 to tr("Teal"), 0xFF2BA640 to tr("Green"),
    0xFFFFA000 to tr("Amber"), 0xFFFF0033 to tr("Red"), 0xFFF0307E to tr("Pink"), 0xFFAB47BC to tr("Purple"),
)

internal fun lookItems(s: AppSettings, e: SettingsEnv): List<PrefItem> {
    val made = GLASSES.indexOfFirst { it.second == listOf(s.glassClear, s.glassBlur, s.glassBend, s.glassRim) }
    val corners = listOf(0 to "Square", 6 to "Small", 12 to "Rounded", 18 to "Large")
    val motions = listOf("full" to "Full", "calm" to "Calm", "off" to "Off")
    val fonts = listOf("inter" to "Inter", "system" to "System font")
    return buildList {
        add(PrefItem.Group("Theme"))
        add(PrefItem.Custom(tr("Theme"), "Theme dark light system wallpaper " + THEMES.joinToString(" ") { it.name }) { ThemePicker(s) { id -> e.scope.launch { e.c.settings.setTheme(id) } } })
        add(PrefItem.Custom(tr("Accent color"), "Accent color") {
            val own = paletteOf(s.copy(accent = 0L), isSystemInDarkTheme(), LocalContext.current).accent
            AccentPicker(ACCENTS, s.accent, own) { e.set(K.accent, it) }
        })
        add(PrefItem.Toggle("Colors from the video", "The accent color follows the video you watch", "The accent color stays the one you chose", s.filmColours, icon = Lucide.Palette) { e.set(K.filmColours, it) })
        add(PrefItem.Slide("Water behind the page", "Soft colours and swells behind everything, for the glass to bend", s.wash, 100, "%", Lucide.WavesHorizontal) { e.set(K.wash, it) })
        add(PrefItem.Group("Glass"))
        add(PrefItem.Toggle("Liquid glass", if (DRAWS_GLASS) "Bars, buttons, boxes and menus are glass that bends what lies behind it" else "Bars, buttons, boxes and menus look like glass. Bending needs Android 13", "Bars, buttons, boxes and menus are plain", s.glass, icon = Lucide.Droplets) { e.set(K.glass, it) })
        if (s.glass) {
            add(PrefItem.Segments("Kind of glass", null, GLASSES.map { it.first }, made, Lucide.Layers) { i ->
                val (clear, blur, bend, rim) = GLASSES[i].second
                e.edit { it[K.glassClear] = clear; it[K.glassBlur] = blur; it[K.glassBend] = bend; it[K.glassRim] = rim }
            })
            add(PrefItem.Slide("Clearness", null, s.glassClear, 100, "%", Lucide.Eye) { e.set(K.glassClear, it) })
            if (DRAWS_GLASS) {
                add(PrefItem.Slide("Blur", null, s.glassBlur, 24, "", Lucide.CircleSlash) { e.set(K.glassBlur, it) })
                add(PrefItem.Slide("Bending at the edge", null, s.glassBend, 100, "%", Lucide.SquareRoundCorner) { e.set(K.glassBend, it) })
            }
            add(PrefItem.Slide("Light on the edge", null, s.glassRim, 100, "%", Lucide.Sun) { e.set(K.glassRim, it) })
            if (DRAWS_GLASS) add(PrefItem.Toggle("Rainbow edge", "The edge splits light into colours, like a prism", checked = s.glassRainbow, icon = Lucide.Contrast) { e.set(K.glassRainbow, it) })
        }
        add(PrefItem.Group("Text and shape"))
        add(PrefItem.Segments("Font", null, fonts.map { it.second }, fonts.indexOfFirst { it.first == s.font }, Lucide.Type) { e.set(K.font, fonts[it].first) })
        add(PrefItem.Segments("Corners", "Thumbnails, menus and bars", corners.map { it.second }, corners.indexOfFirst { it.first == s.corners }, Lucide.SquareRoundCorner) { e.set(K.corners, corners[it].first) })
        add(PrefItem.Group("Motion"))
        add(PrefItem.Segments("Motion", "Nothing moves by itself: everything rests as soon as it has arrived", motions.map { it.second }, motions.indexOfFirst { it.first == s.motion }, Lucide.Feather) { e.set(K.motion, motions[it].first) })
        add(PrefItem.Toggle("Water seek bar", "The line is the surface of water and answers to your finger", "A plain line", s.waterBar, icon = Lucide.WavesHorizontal) { e.set(K.waterBar, it) })
        add(PrefItem.Toggle("Ambient light", "The colours of the video glow softly around it", "No light around the video", s.ambientMode, icon = Lucide.Sun) { e.set(K.ambientMode, it) })
        add(PrefItem.Action("Back to the usual look", "Brings back the look of a fresh install. The theme and the font stay", Lucide.RotateCcw) {
            e.edit { for (k in LOOK) it.remove(k) }
        })
    }
}

private val LOOK = listOf(
    K.accent, K.filmColours, K.glass, K.glassClear, K.glassBlur, K.glassBend, K.glassRim, K.glassRainbow, K.wash, K.motion, K.waterBar, K.ambientMode, K.corners,
)

/** Glass, motion, water bar, ambient light, buffer, thumbnails and previews of the three presets. */
private class Preset(
    val name: String, val about: String,
    val glass: Boolean, val motion: String, val waterBar: Boolean, val ambient: Boolean, val buffer: String, val thumbs: String, val previews: Boolean,
) {
    fun fits(s: AppSettings) = s.glass == glass && s.motion == motion && s.waterBar == waterBar && s.ambientMode == ambient &&
        s.buffer == buffer && s.thumbs == thumbs && s.seekbarThumbnails == previews
}

private fun presets() = listOf(
    Preset(tr("Everything"), tr("Glass, motion, ambient light, previews and the sharpest thumbnails"), true, "full", true, true, "long", "sharp", true),
    Preset(tr("Balanced"), tr("All of the look, with a shorter buffer and lighter thumbnails"), true, "full", true, true, "medium", "medium", true),
    Preset(tr("Lightest"), tr("No glass, motion or glow, small thumbnails and a short buffer. For weak phones and batteries"), false, "off", false, false, "short", "small", false),
)

internal fun performanceItems(s: AppSettings, e: SettingsEnv): List<PrefItem> {
    val presets = presets()
    val now = presets.indexOfFirst { it.fits(s) }
    val buffers = listOf("short" to "Short", "medium" to "Medium", "long" to "Long")
    val thumbs = listOf("small" to "Small", "medium" to "Medium", "sharp" to "Sharpest")
    return listOf(
        PrefItem.Segments("Everything at once", presets.getOrNull(now)?.about ?: "Your own mix of the settings below", presets.map { it.name }, now, Lucide.Gauge) { i ->
            val p = presets[i]
            e.edit {
                it[K.glass] = p.glass; it[K.motion] = p.motion; it[K.waterBar] = p.waterBar; it[K.ambientMode] = p.ambient
                it[K.buffer] = p.buffer; it[K.thumbs] = p.thumbs; it[K.seekbarThumbnails] = p.previews
            }
        },
        PrefItem.Group("What costs the most"),
        PrefItem.Toggle("Liquid glass", "Drawn anew whenever the page below it moves", "Plain surfaces, the cheapest to draw", s.glass, icon = Lucide.Droplets) { e.set(K.glass, it) },
        PrefItem.Toggle("Ambient light", "Looks at the video about once a second", "No light around the video", s.ambientMode, icon = Lucide.Sun) { e.set(K.ambientMode, it) },
        PrefItem.Toggle("Water seek bar", "Drawn only while it is in sight and moves", "A plain line", s.waterBar, icon = Lucide.WavesHorizontal) { e.set(K.waterBar, it) },
        PrefItem.Group("Memory and data"),
        PrefItem.Segments("Buffer", "How much of a video is loaded ahead. Short saves memory and data, long helps on a weak network", buffers.map { it.second }, buffers.indexOfFirst { it.first == s.buffer }, Lucide.Download) { e.set(K.buffer, buffers[it].first) },
        PrefItem.Segments("Thumbnails", "Sharper pictures take more memory and data", thumbs.map { it.second }, thumbs.indexOfFirst { it.first == s.thumbs }, Lucide.Image) { e.set(K.thumbs, thumbs[it].first) },
    )
}

/** Every theme as a small picture of itself. */
@Composable
private fun ThemePicker(s: AppSettings, onPick: (String) -> Unit) {
    val choices = buildList {
        add("sea" to tr("Sea (day and night)"))
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) add("wallpaper" to tr("Wallpaper"))
        add("system" to tr("System")); add("dark" to tr("Dark")); add("light" to tr("Light"))
        THEMES.forEach { add(it.id to it.name) }
    }
    val context = LocalContext.current
    val night = isSystemInDarkTheme()
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 14.dp, vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        choices.forEach { (id, name) ->
            val p = paletteOf(s.copy(theme = id), night, context)
            val chosen = s.theme == id
            val shape = RoundedCornerShape(14.dp)
            Column(
                Modifier.width(84.dp).pressable(onClick = { onPick(id) }, sink = 0.94f, corner = 14.dp, highlight = false, role = Role.RadioButton).semantics { selected = chosen },
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Box(
                    Modifier.fillMaxWidth().height(58.dp).border(if (chosen) 2.dp else 1.dp, if (chosen) Iruka.pal.accent else Iruka.pal.border, shape).clip(shape).drawBehind {
                        fun bar(c: Color, x: Float, y: Float, w: Float, h: Float) = drawRoundRect(c, Offset(size.width * x, size.height * y), Size(size.width * w, size.height * h), CornerRadius(size.height * h / 2))
                        drawRect(p.bg)
                        bar(p.surface2, 0.1f, 0.14f, 0.8f, 0.17f)
                        bar(p.hover, 0.1f, 0.42f, 0.38f, 0.2f)
                        bar(p.hover, 0.52f, 0.42f, 0.38f, 0.2f)
                        bar(p.text3, 0.1f, 0.78f, 0.8f, 0.07f)
                        bar(p.accent, 0.1f, 0.78f, 0.42f, 0.07f)
                    },
                )
                Text(tr(name), Modifier.padding(top = 5.dp), style = MaterialTheme.typography.labelSmall, color = if (chosen) Iruka.pal.accent else Iruka.pal.text2, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}
