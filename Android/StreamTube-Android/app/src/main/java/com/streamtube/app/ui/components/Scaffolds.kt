package com.streamtube.app.ui.components

import com.streamtube.app.ui.icons.Lucide
import androidx.compose.ui.res.stringResource
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.collectAsState
import com.streamtube.app.data.update.UpdateState
import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.LocalContainer
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.streamtube.app.R
import com.streamtube.app.ui.look.Iruka
import com.streamtube.app.ui.look.LocalBackdrop
import com.streamtube.app.ui.look.LocalWater
import com.streamtube.app.ui.look.behindGlass
import com.streamtube.app.ui.look.glass
import com.streamtube.app.ui.look.slab
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.ui.graphics.SolidColor
import com.streamtube.app.ui.look.rememberBackdrop
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import com.streamtube.app.ui.LocalActions
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/**
 * A screen whose header slides away while scrolling down and comes back on any scroll up,
 * then settles fully shown or hidden, like YouTube's top bar.
 */
@Composable
fun HideOnScrollScaffold(
    header: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.(PaddingValues) -> Unit,
) {
    var headerHeight by remember { mutableIntStateOf(0) }
    val offset = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    val connection = remember {
        object : NestedScrollConnection {
            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                val target = (offset.value + available.y).coerceIn(-headerHeight.toFloat(), 0f)
                scope.launch { offset.snapTo(target) }
                return Offset.Zero
            }

            override suspend fun onPostFling(consumed: Velocity, available: Velocity): Velocity {
                val h = headerHeight.toFloat()
                if (offset.value != 0f && offset.value != -h) {
                    offset.animateTo(if (offset.value < -h / 2) -h else 0f, tween(180))
                }
                return Velocity.Zero
            }
        }
    }
    // Tapping the current tab again scrolls to the top: bring the header back too.
    val reselect = com.streamtube.app.ui.LocalTabReselect.current
    androidx.compose.runtime.LaunchedEffect(reselect) { reselect.collect { offset.animateTo(0f, tween(180)) } }
    val density = LocalDensity.current
    val water = LocalWater.current
    val backdrop = rememberBackdrop()
    val bottom = LocalBottomSpace.current
    // The water behind the page goes along with it a little.
    val ripple = remember(water) {
        object : NestedScrollConnection {
            override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
                water?.let { it.scrolled -= consumed.y }
                return Offset.Zero
            }
        }
    }
    Box(modifier.fillMaxSize().nestedScroll(ripple).nestedScroll(connection)) {
        val top = with(density) { headerHeight.toDp() }
        Box(Modifier.fillMaxSize().behindGlass(backdrop)) { content(PaddingValues(top = top, bottom = bottom)) }
        TopShade()
        Box(
            Modifier.fillMaxWidth()
                .offset { IntOffset(0, offset.value.roundToInt()) }
                .onSizeChanged { headerHeight = it.height }
        ) { CompositionLocalProvider(LocalBackdrop provides backdrop) { header() } }
    }
}

/** Keeps the clock and the battery readable while the page passes below them. */
@Composable
fun TopShade() {
    val bg = Iruka.pal.bg
    val high = WindowInsets.statusBars.asPaddingValues().calculateTopPadding() + 14.dp
    Box(Modifier.fillMaxWidth().height(high).drawBehind {
        drawRect(Brush.verticalGradient(0f to bg.copy(alpha = 0.88f), 0.6f to bg.copy(alpha = 0.6f), 1f to bg.copy(alpha = 0f)))
    })
}

/** Room at the end of a page for the bar that floats over it. */
val LocalBottomSpace = staticCompositionLocalOf { 0.dp }

/** "Iruka" as the desktop app writes it. */
@Composable
fun AppLogo(modifier: Modifier = Modifier, size: Int = 26, name: Boolean = true) {
    val p = Iruka.pal
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        Image(painterResource(R.drawable.ic_logo_mark), null, Modifier.size(size.dp))
        if (!name) return@Row
        Spacer(Modifier.width(8.dp))
        val word = stringResource(R.string.app_name)
        Text(
            buildAnnotatedString {
                append(word.dropLast(2))
                withStyle(SpanStyle(color = p.accent)) { append(word.takeLast(2)) }
            },
            fontSize = (size * 0.7f).sp, fontWeight = FontWeight.Medium, letterSpacing = (-0.3).sp, color = p.text, maxLines = 1,
        )
    }
}

/** A round button that sinks and springs back; the glass under it belongs to the bar it is in. */
@Composable
fun BarButton(icon: ImageVector, name: String, modifier: Modifier = Modifier, tint: Color = Iruka.pal.text, onClick: () -> Unit) {
    Box(
        modifier.size(44.dp).pressable(onClick = onClick, sink = 0.86f, corner = 22.dp),
        contentAlignment = Alignment.Center,
    ) { Icon(icon, name, Modifier.size(21.dp), tint = tint) }
}

/** A small number on the corner of a button, while there is something to count. */
@Composable
fun Badged(count: Int, content: @Composable () -> Unit) {
    val p = Iruka.pal
    Box {
        content()
        androidx.compose.animation.AnimatedVisibility(
            count > 0, Modifier.align(Alignment.TopEnd).padding(top = 5.dp, end = 3.dp),
            enter = androidx.compose.animation.scaleIn(Iruka.look.spring(420f, 0.5f)) + androidx.compose.animation.fadeIn(), exit = androidx.compose.animation.scaleOut() + androidx.compose.animation.fadeOut(),
        ) {
            // the number stays while it shrinks away
            val shown = remember { mutableIntStateOf(count) }
            if (count > 0) shown.intValue = count
            Box(Modifier.drawBehind { drawRoundRect(p.accent, cornerRadius = androidx.compose.ui.geometry.CornerRadius(size.height / 2)) }.height(16.dp).widthIn(min = 16.dp).padding(horizontal = 4.dp), contentAlignment = Alignment.Center) {
                Text(if (shown.intValue > 9) "9+" else "${shown.intValue}", color = p.onAccent, fontSize = 10.sp, lineHeight = 12.sp, fontWeight = FontWeight.Bold)
            }
        }
    }
}

/** Top bar of the four main tabs, the desktop's three pieces of glass: the name, search and settings. */
@Composable
fun MainTopBar(extraActions: @Composable RowScope.() -> Unit = {}) {
    val actions = LocalActions.current
    val p = Iruka.pal
    val c = LocalContainer.current
    val room by c.together.state.collectAsState()
    val inRoom = room.stage != com.streamtube.app.data.together.RoomStage.Out
    // the search box keeps its room on a narrow phone
    val crowded = inRoom && androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp < 420
    Row(
        Modifier.fillMaxWidth().statusBarsPadding().padding(horizontal = 12.dp, vertical = 6.dp).height(44.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(Modifier.fillMaxHeight().glass().padding(start = 11.dp, end = if (crowded) 11.dp else 15.dp), contentAlignment = Alignment.Center) { AppLogo(name = !crowded) }
        Row(
            Modifier.weight(1f).fillMaxHeight().glass().pressable(onClick = { actions.openSearch() }, sink = 0.97f, corner = 22.dp).padding(start = 16.dp, end = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(stringResource(R.string.action_search), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, color = p.text2, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Icon(Lucide.Search, null, Modifier.size(20.dp), tint = p.text)
        }
        Row(Modifier.fillMaxHeight().glass(), verticalAlignment = Alignment.CenterVertically) {
            extraActions()
            if (inRoom) Badged(if (room.waiting.isNotEmpty()) room.waiting.size else 0) { BarButton(Lucide.UsersRound, tr("Watch together"), tint = p.accent) { actions.openRoom() } }
            if (com.streamtube.app.ui.LocalSettings.current.bell) {
                val bell by c.bell.state.collectAsState()
                Badged(bell.unseen) { BarButton(Lucide.Bell, tr("Notifications")) { actions.openBell() } }
            }
            val updater = c.updater
            val update by updater.state.collectAsState()
            if (update is UpdateState.Available || update is UpdateState.ReadyToInstall) BarButton(Lucide.Sparkles, tr("New update available"), tint = p.accent) { updater.openDialog() }
            BarButton(Lucide.Settings, stringResource(R.string.action_settings)) { actions.openSettings() }
        }
    }
}

/** Top bar of secondary pages: back, title and actions on one piece of glass. */
@Composable
fun BackTopBar(title: String, subtitle: String? = null, actions: @Composable RowScope.() -> Unit = {}) {
    val app = LocalActions.current
    Row(
        Modifier.fillMaxWidth().statusBarsPadding().padding(horizontal = 12.dp, vertical = 6.dp).height(48.dp).glass().padding(horizontal = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BarButton(Lucide.ArrowLeft, stringResource(R.string.action_back)) { app.back() }
        Column(Modifier.weight(1f).padding(start = 4.dp, end = 8.dp)) {
            Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (subtitle != null) Text(subtitle, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, lineHeight = 14.sp)
        }
        actions()
    }
}

/** The search box at the top of a list: a slab of the page's own glass, with the hint inside and a cross to empty it. */
@Composable
fun SearchField(value: String, hint: String, modifier: Modifier = Modifier, onChange: (String) -> Unit) {
    val p = Iruka.pal
    Row(
        modifier.padding(horizontal = 12.dp, vertical = 6.dp).fillMaxWidth().slab(100.dp).padding(horizontal = 16.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Lucide.Search, null, Modifier.size(20.dp), tint = p.text2)
        Spacer(Modifier.width(12.dp))
        Box(Modifier.weight(1f)) {
            if (value.isEmpty()) Text(hint, color = p.text2, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
            BasicTextField(
                value, onChange, Modifier.fillMaxWidth(), singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(color = p.text), cursorBrush = SolidColor(p.accent),
            )
        }
        if (value.isNotEmpty()) IconButton(onClick = { onChange("") }, modifier = Modifier.size(24.dp)) { Icon(Lucide.X, stringResource(R.string.settings_clear), Modifier.size(20.dp)) }
    }
}
