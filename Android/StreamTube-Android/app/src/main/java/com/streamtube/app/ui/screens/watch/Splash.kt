package com.streamtube.app.ui.screens.watch

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.streamtube.app.ui.icons.Lucide
import com.streamtube.app.ui.look.Iruka
import com.streamtube.app.ui.look.Kind
import com.streamtube.app.ui.look.glass
import kotlin.math.abs
import kotlinx.coroutines.launch

/**
 * A drop that falls on the film where it was tapped twice, with the rings it sends over the
 * picture. Every further tap ([beat]) shoves it along and starts new rings.
 */
@Composable
internal fun SeekSplash(seconds: Int, forward: Boolean, beat: Int, modifier: Modifier = Modifier) {
    val look = Iruka.look
    val there = remember { Animatable(if (look.lively) 0.5f else 1f) }
    val push = remember { Animatable(0f) }
    val age = remember { Animatable(1f) }
    val way = if (forward) 1f else -1f
    LaunchedEffect(Unit) { there.animateTo(1f, spring(0.58f, 460f)) }
    LaunchedEffect(beat) {
        if (!look.lively) return@LaunchedEffect
        launch { push.animateTo(0f, spring(0.5f, 300f), initialVelocity = 330f * way) }
        age.snapTo(0f)
        age.animateTo(1f, tween(750, easing = LinearEasing))
    }
    Row(
        modifier
            .graphicsLayer {
                translationX = push.value * density
                val pull = abs(push.value).coerceAtMost(16f)
                // shoved, it gets longer and thinner, as water does
                scaleX = there.value * (1f + pull * 0.008f)
                scaleY = there.value * (1f - pull * 0.006f)
                alpha = ((there.value - 0.4f) * 4f).coerceIn(0f, 1f)
            }
            .drawBehind {
                for (late in listOf(0f, 0.13f)) {
                    val t = (age.value * 0.75f - late) / 0.62f
                    if (t <= 0f || t >= 1f) continue
                    val far = (4f + 40f * (1f - (1f - t) * (1f - t) * (1f - t))) * density
                    val at = Size(size.width + far * 2, size.height + far * 2)
                    drawRoundRect(Color.White.copy(alpha = 0.5f * (1f - t) * (1f - t)), Offset(-far, -far), at, CornerRadius(at.height / 2), Stroke((3f - 1.5f * t) * density))
                }
            }
            .glass(Kind.Film, shadow = 0.dp).padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (!forward) { Icon(Lucide.FastForward, null, Modifier.size(18.dp).graphicsLayer { scaleX = -1f }, tint = Color.White); Spacer(Modifier.width(8.dp)) }
        Text(if (forward) "+${seconds}s" else "−${seconds}s", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
        if (forward) { Spacer(Modifier.width(8.dp)); Icon(Lucide.FastForward, null, Modifier.size(18.dp), tint = Color.White) }
    }
}
