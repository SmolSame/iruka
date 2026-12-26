package com.streamtube.app.ui.look

import android.content.Context
import android.graphics.Bitmap
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.toArgb
import androidx.core.graphics.ColorUtils
import coil3.SingletonImageLoader
import coil3.request.ImageRequest
import coil3.request.allowHardware
import coil3.toBitmap
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The accent colour of the video that is open: the liveliest one of its thumbnail. One for the whole
 * video, so nothing flickers while it plays and playing costs nothing more.
 * (The desktop app's `src/ui/film_colour.rs`.)
 */
class FilmColour(context: Context, scope: CoroutineScope, video: Flow<String?>) {
    private val _colour = MutableStateFlow<Color?>(null)
    val colour: StateFlow<Color?> = _colour.asStateFlow()

    init {
        scope.launch {
            // the id of the video that is open, null while there is none or nobody wants its colour
            video.distinctUntilChanged().collectLatest { id ->
                _colour.value = if (id == null) null else runCatching {
                    val ask = ImageRequest.Builder(context).data("https://i.ytimg.com/vi/$id/mqdefault.jpg").size(160).allowHardware(false).build()
                    val picture = SingletonImageLoader.get(context).execute(ask).image?.toBitmap() ?: return@runCatching null
                    withContext(Dispatchers.Default) { liveliest(pixels(picture)) }
                }.getOrNull()
            }
        }
    }

    private fun pixels(b: Bitmap) = IntArray(b.width * b.height).also { b.getPixels(it, 0, b.width, 0, 0, b.width, b.height) }
}

private const val HUES = 36

/**
 * The colour there is most of, where a strong one counts for more than a pale one. Null for a
 * picture that is as good as grey.
 */
internal fun liveliest(pixels: IntArray): Color? {
    // per hue: weight, and the sum of saturation
    val weight = FloatArray(HUES)
    val sat = FloatArray(HUES)
    var strong = 0
    val hsl = FloatArray(3)
    for (p in pixels) {
        ColorUtils.colorToHSL(p, hsl)
        val (h, s, l) = hsl
        // how far it is from grey, which "saturation" says nothing about near black and white
        val chroma = s * (1f - kotlin.math.abs(2f * l - 1f))
        if (chroma < 0.18f) continue
        strong++
        val i = (h / 360f * HUES).toInt().coerceIn(0, HUES - 1)
        // skin, wood and sand are in every picture and are not what it looks like
        val plain = h in 7.2f..43.2f && s < 0.65f
        val w = chroma * chroma * if (plain) 0.35f else 1f
        weight[i] += w
        sat[i] += w * s
    }
    if (pixels.isEmpty() || strong < pixels.size * 0.03f) return null
    fun before(i: Int) = (i + HUES - 1) % HUES
    fun after(i: Int) = (i + 1) % HUES
    val best = (0 until HUES).maxBy { weight[before(it)] + weight[it] + weight[after(it)] }
    val all = weight[before(best)] + weight[best] + weight[after(best)]
    // the middle of the three, as far as each one pulls it
    val h = (best + 0.5f + (weight[after(best)] - weight[before(best)]) / all) / HUES * 360f
    val s = ((sat[before(best)] + sat[best] + sat[after(best)]) / all).coerceIn(0.45f, 0.85f)
    return Color(ColorUtils.HSLToColor(floatArrayOf((h + 360f) % 360f, s, 0.55f)))
}

private fun contrast(a: Color, b: Color): Float {
    val (x, y) = a.luminance() to b.luminance()
    return (maxOf(x, y) + 0.05f) / (minOf(x, y) + 0.05f)
}

/** Puts [film] in place of the theme's own accent, as light or dark as this page needs it to be read. */
fun Palette.wearing(film: Color): Palette {
    val hsl = FloatArray(3).also { ColorUtils.colorToHSL(film.toArgb(), it) }
    hsl[2] = if (dark) 0.62f else 0.5f
    var c = Color(ColorUtils.HSLToColor(hsl))
    val page = bg.copy(alpha = 1f)
    while (contrast(c, page) < 4.5f && hsl[2] > 0.12f && hsl[2] < 0.92f) {
        hsl[2] += if (dark) 0.02f else -0.02f
        c = Color(ColorUtils.HSLToColor(hsl))
    }
    return copy(accent = c, onAccent = inkOn(c))
}
