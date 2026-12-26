package com.streamtube.app.ui.screens.watch

import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.icons.Lucide
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.streamtube.app.data.Rating
import com.streamtube.app.player.PlayerState
import com.streamtube.app.ui.LocalActions
import com.streamtube.app.ui.components.pressable
import com.streamtube.app.ui.look.Kind
import com.streamtube.app.ui.look.glass
import com.streamtube.app.ui.look.tinted
import com.streamtube.app.ui.LocalSettings
import androidx.compose.ui.platform.LocalResources
import com.streamtube.app.util.Format

/** The row under the fullscreen seek bar, like YouTube's: like, dislike, comments, save, share. */
@Composable
fun FullscreenActions(vm: WatchViewModel, state: PlayerState, onComments: () -> Unit, onSave: () -> Unit, onMore: () -> Unit = {}, commentsOpen: Boolean = false) {
    val actions = LocalActions.current
    val settings = LocalSettings.current
    val rating by vm.rating.collectAsState()
    val votes by vm.votes.collectAsState()
    val comments by vm.comments.collectAsState()
    val live by vm.liveChat.collectAsState()
    val d = state.details
    val liked = rating == Rating.Liked
    val disliked = rating == Rating.Disliked
    Row(
        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        val likes = (d?.likeCount?.takeIf { it >= 0 } ?: votes?.likes)?.takeIf { it >= 0 }
        FsButton(if (liked) Lucide.SolidThumbsUp else Lucide.ThumbsUp, likes?.let { Format.compact(LocalResources.current, it + if (liked) 1 else 0) } ?: tr("Like")) { vm.toggleLike() }
        FsButton(if (disliked) Lucide.SolidThumbsDown else Lucide.ThumbsDown, votes?.dislikes?.takeIf { it >= 0 }?.let { Format.compact(LocalResources.current, it + if (disliked) 1 else 0) } ?: tr("Dislike")) { vm.toggleDislike() }
        if (!settings.hideComments) {
            val label = if (live != null) tr("Live chat") else comments?.state?.collectAsState()?.value?.countText ?: tr("Comments")
            FsButton(Lucide.MessageSquareText, label, selected = commentsOpen, onClick = onComments)
        }
        FsButton(Lucide.ListPlus, tr("Save"), onClick = onSave)
        state.current?.let { v -> FsButton(Lucide.Share2, tr("Share")) { actions.share(v.title, v.url) } }
        if (state.details?.related?.any { it is com.streamtube.app.data.model.VideoItem } == true) {
            FsButton(Lucide.ChevronUp, tr("More videos"), onClick = onMore)
        }
    }
}

@Composable
private fun FsButton(icon: ImageVector, label: String, selected: Boolean = false, onClick: () -> Unit) {
    val fg = if (selected) Color.Black else Color.White
    Row(
        Modifier.pressable(onClick = onClick, sink = 0.94f, corner = 100.dp).then(if (selected) Modifier.tinted(Color.White) else Modifier.glass(Kind.Film, shadow = 0.dp))
            .padding(horizontal = 13.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icon, null, tint = fg, modifier = Modifier.size(18.dp))
        Spacer(Modifier.width(6.dp))
        Text(label, color = fg, fontSize = 13.sp, maxLines = 1)
    }
}
