package com.streamtube.app.ui.screens.settings

import com.streamtube.app.data.Topics
import com.streamtube.app.ui.icons.Lucide
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.material3.ButtonDefaults
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import com.streamtube.app.ui.components.IconButton
import com.streamtube.app.ui.components.SearchField
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import com.streamtube.app.ui.components.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.datastore.preferences.core.Preferences
import com.streamtube.app.AppContainer
import com.streamtube.app.R
import com.streamtube.app.BuildConfig
import com.streamtube.app.data.backup.FullBackup
import com.streamtube.app.data.backup.SubscriptionFormats
import com.streamtube.app.data.prefs.AppSettings
import com.streamtube.app.data.prefs.K
import com.streamtube.app.data.prefs.SbCategory
import com.streamtube.app.data.prefs.SegmentAction
import com.streamtube.app.data.services.SponsorBlock
import com.streamtube.app.ui.AppActions
import com.streamtube.app.ui.LocalActions
import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.components.LocalBottomSpace
import com.streamtube.app.ui.components.pressable
import com.streamtube.app.ui.look.Iruka
import com.streamtube.app.ui.look.slab
import com.streamtube.app.ui.look.tinted
import com.streamtube.app.ui.LocalContainer
import com.streamtube.app.ui.LocalSettings
import com.streamtube.app.ui.components.AppLogo
import com.streamtube.app.ui.components.BackTopBar
import com.streamtube.app.ui.components.StateMessage
import com.streamtube.app.ui.theme.StreamTubeTheme
import androidx.compose.ui.platform.LocalResources
import com.streamtube.app.util.Format
import com.streamtube.app.util.speed
import java.util.Locale
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

data class SettingsCategory(val key: String, val title: String, val summary: String, val icon: ImageVector)

private fun settingsCategories(context: Context) = listOf(
    SettingsCategory("look", tr("Appearance"), tr("Theme, glass, water, corners and motion"), Lucide.Palette),
    SettingsCategory("performance", tr("Performance"), tr("Full, balanced or light: what the look and the buffer may cost"), Lucide.Gauge),
    SettingsCategory("general", context.getString(R.string.settings_category_general), context.getString(R.string.settings_category_general_summary), Lucide.LayoutGrid),
    SettingsCategory("content", context.getString(R.string.settings_category_content), context.getString(R.string.settings_category_content_summary), Lucide.Eye),
    SettingsCategory("player", context.getString(R.string.settings_category_player), context.getString(R.string.settings_category_player_summary), Lucide.CirclePlay),
    SettingsCategory("gestures", context.getString(R.string.settings_category_gestures), context.getString(R.string.settings_category_gestures_summary), Lucide.MoveVertical),
    SettingsCategory("captions", context.getString(R.string.settings_category_captions), context.getString(R.string.settings_category_captions_summary), Lucide.Captions),
    SettingsCategory("shorts", context.getString(R.string.settings_category_shorts), context.getString(R.string.settings_category_shorts_summary), Lucide.Zap),
    SettingsCategory("sponsorblock", context.getString(R.string.settings_category_sponsorblock), context.getString(R.string.settings_category_sponsorblock_summary), Lucide.Ban),
    SettingsCategory("ryd", context.getString(R.string.settings_category_ryd), context.getString(R.string.settings_category_ryd_summary), Lucide.ThumbsDown),
    SettingsCategory("dearrow", context.getString(R.string.settings_category_dearrow), context.getString(R.string.settings_category_dearrow_summary), Lucide.Type),
    SettingsCategory("downloads", context.getString(R.string.settings_category_downloads), context.getString(R.string.settings_category_downloads_summary), Lucide.Download),
    SettingsCategory("privacy", context.getString(R.string.settings_category_privacy), context.getString(R.string.settings_category_privacy_summary), Lucide.ShieldCheck),
    SettingsCategory("backup", context.getString(R.string.settings_category_backup), context.getString(R.string.settings_category_backup_summary), Lucide.Upload),
    SettingsCategory("network", context.getString(R.string.settings_category_network), context.getString(R.string.settings_category_network_summary), Lucide.Network),
    SettingsCategory("about", context.getString(R.string.settings_category_about), context.getString(R.string.settings_category_about_summary), Lucide.Info),
)

private val QUALITIES get() = listOf(0 to tr("Auto"), 2160 to "2160p (4K)", 1440 to "1440p", 1080 to "1080p", 720 to "720p", 480 to "480p", 360 to "360p", 240 to "240p", 144 to "144p")
private val DL_QUALITIES = listOf(2160 to "2160p (4K)", 1440 to "1440p", 1080 to "1080p", 720 to "720p", 480 to "480p", 360 to "360p")
private val LANGUAGES = listOf(
    "" to "", "en" to "English", "es" to "Español", "fr" to "Français", "de" to "Deutsch", "it" to "Italiano",
    "pt" to "Português", "ru" to "Русский", "uk" to "Українська", "pl" to "Polski", "nl" to "Nederlands", "tr" to "Türkçe",
    "ar" to "العربية", "hi" to "हिन्दी", "ja" to "日本語", "ko" to "한국어", "zh-CN" to "中文 (简体)", "zh-TW" to "中文 (繁體)",
    "id" to "Bahasa Indonesia", "vi" to "Tiếng Việt", "th" to "ไทย",
)
private val REGION_CODES = listOf(
    "", "US", "GB", "IN", "CA", "AU", "DE", "FR", "ES", "IT", "NL", "PL", "SE", "BR", "MX",
    "AR", "JP", "KR", "TW", "RU", "UA", "TR", "ID", "PH", "VN", "TH", "EG", "SA", "ZA", "NG",
)

/** What a settings page needs to change things. */
class SettingsEnv(
    val c: AppContainer,
    val actions: AppActions,
    val scope: CoroutineScope,
    val context: Context,
    val pickImport: () -> Unit,
    val pickRestore: () -> Unit,
    val export: (ExportKind) -> Unit,
) {
    fun edit(change: (androidx.datastore.preferences.core.MutablePreferences) -> Unit) { scope.launch { c.settings.edit { change(it) } } }
    fun <T> set(key: Preferences.Key<T>, value: T) { scope.launch { c.settings.set(key, value) } }
    fun copy(label: String, text: String) {
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        cm.setPrimaryClip(ClipData.newPlainText(label, text))
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) actions.toast(tr("{0} copied", label))
    }
}

enum class ExportKind(val fileName: String, val mime: String) {
    NewPipe("newpipe_subscriptions.json", "application/json"),
    Opml("subscriptions.opml", "text/x-opml"),
    Takeout("subscriptions.csv", "text/csv"),
    Full("iruka_backup.json", "application/json"),
}

private fun qualityIndex(list: List<Pair<Int, String>>, v: Int) = list.indexOfFirst { it.first == v }.coerceAtLeast(0)
private fun <T> idx(list: List<Pair<T, *>>, v: T) = list.indexOfFirst { it.first == v }.coerceAtLeast(0)

/** Settings items of one category, built from the current settings. */
fun categoryItems(key: String, s: AppSettings, env: SettingsEnv): List<PrefItem> = when (key) {
    "look" -> lookItems(s, env)
    "performance" -> performanceItems(s, env)
    "general" -> generalItems(s, env)
    "content" -> contentItems(s, env)
    "player" -> playerItems(s, env)
    "gestures" -> gestureItems(s, env)
    "captions" -> captionItems(s, env)
    "shorts" -> shortsItems(s, env)
    "sponsorblock" -> sponsorBlockItems(s, env)
    "ryd" -> rydItems(s, env)
    "dearrow" -> deArrowItems(s, env)
    "downloads" -> downloadItems(s, env)
    "privacy" -> privacyItems(s, env)
    "backup" -> backupItems(env)
    "network" -> networkItems(s, env)
    "about" -> aboutItems(s, env)
    else -> emptyList()
}

private fun generalItems(s: AppSettings, e: SettingsEnv): List<PrefItem> {
    val context = e.context
    val appLocale = context.resources.configuration.locales[0]
    val starts = listOf("home" to R.string.nav_home, "shorts" to R.string.nav_shorts, "subscriptions" to R.string.nav_subs, "library" to R.string.nav_you)
    val columns = listOf(context.getString(R.string.settings_automatic)) + (1..4).map {
        context.resources.getQuantityString(R.plurals.settings_column_count, it, it)
    }
    return listOf(
        PrefItem.Group(context.getString(R.string.settings_group_layout)),
        PrefItem.Choice(
            context.getString(R.string.settings_start_page), starts.map { context.getString(it.second) },
            idx(starts, s.startPage), description = context.getString(R.string.settings_start_page_summary), icon = Lucide.House,
        ) { e.set(K.startPage, starts[it].first) },
        PrefItem.Choice(
            context.getString(R.string.settings_grid_columns), columns, s.gridColumns.takeIf { it in columns.indices } ?: 0,
            description = context.getString(R.string.settings_grid_columns_summary), icon = Lucide.LayoutGrid,
        ) { e.set(K.gridColumns, it) },
        PrefItem.Toggle(
            context.getString(R.string.settings_nav_labels), context.getString(R.string.settings_nav_labels_on), context.getString(R.string.settings_nav_labels_off),
            s.showNavLabels, icon = Lucide.Tag,
        ) { e.set(K.showNavLabels, it) },
        PrefItem.Toggle(
            context.getString(R.string.settings_rounded), context.getString(R.string.settings_rounded_on), context.getString(R.string.settings_rounded_off),
            s.roundedThumbnails, icon = Lucide.SquareRoundCorner,
        ) { e.set(K.roundedThumbnails, it) },
        PrefItem.Group("Notifications"),
        PrefItem.Toggle("Notifications", "A bell in the top bar for the channels you follow", "No bell in the top bar", s.bell, icon = Lucide.Bell) { e.set(K.bell, it) },
        PrefItem.Action("Who may notify you", "All, some or nothing, for each channel you subscribe to", Lucide.BellRing, enabled = s.bell) { e.actions.openSubscriptionsManager() },
        PrefItem.Toggle(
            "Show them on the phone", "Iruka looks every half hour while it is closed. YouTube then counts them as seen on your other devices too", "New ones wait in the bell",
            s.bellNotices, enabled = s.bell, icon = Lucide.MonitorSmartphone,
        ) { e.set(K.bellNotices, it) },
        PrefItem.Group(context.getString(R.string.settings_language_group)),
        PrefItem.Action(
            context.getString(R.string.settings_app_language),
            context.getString(if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) R.string.settings_app_language_picker else R.string.settings_app_language_system),
            icon = Lucide.Languages,
            enabled = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU,
        ) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                val uri = Uri.fromParts("package", context.packageName, null)
                try {
                    context.startActivity(Intent(Settings.ACTION_APP_LOCALE_SETTINGS, uri))
                } catch (_: ActivityNotFoundException) {
                    e.actions.toast(context.getString(R.string.settings_app_language_unavailable))
                }
            }
        },
        PrefItem.Choice(
            context.getString(R.string.settings_youtube_language),
            LANGUAGES.map { (code, _) ->
                if (code.isEmpty()) context.getString(R.string.settings_device_language)
                else Locale.forLanguageTag(code).getDisplayName(appLocale)
            },
            idx(LANGUAGES, s.contentLanguage), description = context.getString(R.string.settings_youtube_language_summary),
            icon = Lucide.Languages,
        ) { e.set(K.contentLanguage, LANGUAGES[it].first) },
        PrefItem.Choice(
            context.getString(R.string.settings_region),
            REGION_CODES.map { code ->
                if (code.isEmpty()) context.getString(R.string.settings_automatic)
                else Locale.Builder().setRegion(code).build().getDisplayCountry(appLocale)
            },
            REGION_CODES.indexOf(s.region).coerceAtLeast(0), description = context.getString(R.string.settings_region_summary),
            icon = Lucide.Globe,
        ) { e.set(K.region, REGION_CODES[it]) },
    )
}

private fun contentItems(s: AppSettings, e: SettingsEnv): List<PrefItem> {
    val feeds = listOf("foryou" to "For you", "subscriptions" to "Subscriptions only")
    return listOf(
        PrefItem.Group(e.context.getString(R.string.nav_home)),
        PrefItem.Choice(
            "Home feed", feeds.map { it.second }, idx(feeds, s.homeFeed),
            optionDescriptions = listOf("Related to what you watch, mixed with new uploads from subscriptions", "Only the latest videos from channels you follow"),
        ) { e.set(K.homeFeed, feeds[it].first) },
        PrefItem.Toggle("Hide Explore chips", "Home shows only All and Recently uploaded", "Home shows Gaming, Music, Podcasts, Live and Movies", s.hideExplore) { e.set(K.hideExplore, it) },
        PrefItem.Group(e.context.getString(R.string.settings_group_hidden_videos)),
        PrefItem.Toggle("Hide Shorts", "Shorts are hidden from feeds, search and the Shorts shelf", "Shorts are shown", s.hideShorts) { e.set(K.hideShorts, it) },
        PrefItem.Toggle("Hide Shorts button", "The Shorts tab is removed from the navigation bar", "The Shorts tab is shown", s.hideShortsNavButton) { e.set(K.hideShortsNavButton, it) },
        PrefItem.Toggle("Hide live streams", "Live streams are hidden from feeds", "Live streams are shown", s.hideLive) { e.set(K.hideLive, it) },
        PrefItem.Toggle("Hide upcoming / premieres", "Scheduled videos are hidden", "Scheduled videos are shown", s.hideUpcoming) { e.set(K.hideUpcoming, it) },
        PrefItem.Toggle("Hide watched videos", "Videos in your history are hidden from feeds", "Watched videos show a progress bar", s.hideWatched) { e.set(K.hideWatched, it) },
        PrefItem.Group(e.context.getString(R.string.settings_group_video_details)),
        PrefItem.Toggle("Hide channel avatars", "Feeds show no channel pictures", "Channel pictures are shown", s.hideChannelAvatars) { e.set(K.hideChannelAvatars, it) },
        PrefItem.Toggle("Hide view counts", "View counts are hidden", "View counts are shown", s.hideViewCounts) { e.set(K.hideViewCounts, it) },
        PrefItem.Toggle("Hide subscriber counts", "Subscriber counts are hidden", "Subscriber counts are shown", s.hideSubscriberCounts) { e.set(K.hideSubscriberCounts, it) },
        PrefItem.Group(e.context.getString(R.string.settings_group_watch_page)),
        PrefItem.Toggle("Hide comments", "The comments section is hidden", "Comments are shown", s.hideComments) { e.set(K.hideComments, it) },
        PrefItem.Toggle("Hide related videos", "No suggestions under the video", "Related videos are shown", s.hideRelated) { e.set(K.hideRelated, it) },
        PrefItem.Toggle("Hide description", "The description box is hidden", "The description box is shown", s.hideDescription) { e.set(K.hideDescription, it) },
        PrefItem.Toggle("Hide chapters", "Chapters are hidden from the page and the seek bar", "Chapters are shown", s.hideChapters) { e.set(K.hideChapters, it) },
        PrefItem.Group(e.context.getString(R.string.settings_group_filters)),
        PrefItem.Custom("Blocked keywords", s.blockedKeywords.joinToString(" ")) { BlockedKeywords(s, e) },
        PrefItem.Toggle("Block the subject too", "Looks each keyword up on YouTube, without your account, to learn the names and channels that go with it", "Only titles and channels that say a keyword are hidden", s.blockTopics) { e.set(K.blockTopics, it) },
        PrefItem.Custom("Blocked channels", "unblock") { BlockedChannels(e) },
        PrefItem.Action(
            "Videos marked Not interested",
            if (s.notInterested.isEmpty()) "None" else tr("{0} hidden from your feeds. Tap to show them again.", s.notInterested.size),
            Lucide.RotateCcw,
        ) {
            if (s.notInterested.isNotEmpty()) { e.set(K.notInterested, emptySet()); e.actions.toast("Those videos can show up in your feeds again") }
        },
    )
}

private fun playerItems(s: AppSettings, e: SettingsEnv): List<PrefItem> {
    val codecs = listOf("auto" to "Automatic", "av1" to "AV1", "vp9" to "VP9", "h264" to "H.264 (AVC)")
    val timeouts = listOf(2, 3, 4, 5, 8)
    val miniPlayers = listOf("classic" to "Docked bar (Classic)", "youtube" to "Floating window (YouTube)")
    return listOf(
        PrefItem.Group(e.context.getString(R.string.settings_group_quality)),
        PrefItem.Choice("Default quality on Wi-Fi", QUALITIES.map { it.second }, qualityIndex(QUALITIES, s.qualityWifi), description = "Maximum resolution to start videos at.") { e.set(K.qualityWifi, QUALITIES[it].first) },
        PrefItem.Choice("Default quality on mobile data", QUALITIES.map { it.second }, qualityIndex(QUALITIES, s.qualityMobile)) { e.set(K.qualityMobile, QUALITIES[it].first) },
        PrefItem.Toggle("Remember last quality", "The quality you pick becomes the default", "Each video starts at the default quality", s.rememberQuality) { e.set(K.rememberQuality, it) },
        PrefItem.Choice(
            "Preferred codec", codecs.map { it.second }, idx(codecs, s.preferredCodec),
            optionDescriptions = listOf("Picks what your device decodes best", "Best quality per bit; needs hardware support for smooth playback", "Widely supported, up to 4K", "Most compatible, max 1080p, least battery use"),
        ) { e.set(K.preferredCodec, codecs[it].first) },
        PrefItem.Group(e.context.getString(R.string.settings_group_playback)),
        floatChoice("Default speed", SPEEDS, s.defaultSpeed, { Format.speed(it) }) { e.set(K.defaultSpeed, it) },
        PrefItem.Toggle("Remember speed per channel", "Each channel keeps the speed you last used", "Every video starts at the default speed", s.rememberSpeedPerChannel) { e.set(K.rememberSpeedPerChannel, it) },
        PrefItem.Toggle("Autoplay next video", "The next video in the queue or Up next plays", "Playback stops at the end", s.autoplayNext) { e.set(K.autoplayNext, it) },
        PrefItem.Toggle("End screen cards", "The creator's suggested videos and channel show over the last seconds", "End screen cards are hidden", s.showEndScreens) { e.set(K.showEndScreens, it) },
        PrefItem.Toggle("Loop videos by default", "Videos repeat", "Videos play once", s.loop) { e.set(K.loop, it) },
        PrefItem.Toggle("Resume where you left off", "Videos continue from where you stopped", "Videos start from the beginning", s.resumePlayback) { e.set(K.resumePlayback, it) },
        PrefItem.Toggle("Audio only by default", "Videos start as audio, saving data", "Videos start with picture", s.audioOnly) { e.set(K.audioOnly, it) },
        PrefItem.Toggle("Force original audio", "Plays the original language instead of auto-dubbed tracks", "Uses YouTube's default audio track", s.forceOriginalAudio) { e.set(K.forceOriginalAudio, it) },
        PrefItem.Group(e.context.getString(R.string.settings_group_background_pip)),
        PrefItem.Toggle("Background play", "Keeps playing with the screen off or in other apps", "Pauses when you leave the app", s.backgroundPlay) { e.set(K.backgroundPlay, it) },
        PrefItem.Toggle("Picture-in-picture", "Leaving the app during playback opens a small window", "Leaving the app doesn't open a window", s.autoPip) { e.set(K.autoPip, it) },
        PrefItem.Group(e.context.getString(R.string.settings_group_player_layout)),
        PrefItem.Choice(
            "Mini player style", miniPlayers.map { it.second }, idx(miniPlayers, s.miniPlayerStyle),
            optionDescriptions = listOf("A full-width bar above the tabs, with title and buttons", "A small video you can drag, pinch to resize and tuck into the screen edge, like the YouTube app"),
        ) { e.set(K.miniPlayerStyle, miniPlayers[it].first) },
        PrefItem.Toggle("Rotate to fullscreen", "Turning the phone sideways opens fullscreen", "Fullscreen opens only from its button", s.rotateToFullscreen) { e.set(K.rotateToFullscreen, it) },
        PrefItem.Choice("Hide controls after", timeouts.map { tr("{0} seconds", it) }, timeouts.indexOf(s.controlsTimeoutSec).coerceAtLeast(1)) { e.set(K.controlsTimeoutSec, timeouts[it]) },
        PrefItem.Toggle("Show video title in player", "The title shows in the top corner of the player", "The player shows no title", s.showTitleInPlayer) { e.set(K.showTitleInPlayer, it) },
        PrefItem.Toggle("Seek bar preview thumbnails", "Dragging the seek bar shows a preview frame", "Dragging shows only the time", s.seekbarThumbnails) { e.set(K.seekbarThumbnails, it) },
        PrefItem.Toggle("Progress line when controls are hidden", "A thin line stays along the bottom of the video", "The line hides with the controls", s.progressWhenHidden) { e.set(K.progressWhenHidden, it) },
        PrefItem.Toggle("Chapters on the seek bar", "The seek bar is split at chapters", "The seek bar is one line", s.seekbarChapters) { e.set(K.seekbarChapters, it) },
    )
}

private fun gestureItems(s: AppSettings, e: SettingsEnv): List<PrefItem> {
    val seeks = listOf(5, 10, 15, 20, 30)
    return listOf(
        PrefItem.Group(e.context.getString(R.string.settings_group_taps)),
        PrefItem.Choice("Double-tap to seek", seeks.map { tr("{0} seconds", it) }, seeks.indexOf(s.doubleTapSeekSec).coerceAtLeast(1), description = "Double-tap the left or right side of the player to jump back or ahead. Tap again to add more.") { e.set(K.doubleTapSeekSec, seeks[it]) },
        PrefItem.Toggle("Hold for speed", "Touch and hold the player to play faster", "Holding does nothing", s.holdForSpeed) { e.set(K.holdForSpeed, it) },
        floatChoice("Hold speed", HOLD_SPEEDS, s.holdSpeed, { Format.speed(it) }, enabled = s.holdForSpeed) { e.set(K.holdSpeed, it) },
        PrefItem.Group(e.context.getString(R.string.settings_group_swipe_controls)),
        PrefItem.Toggle("Swipe for brightness", "Swipe up or down on the left side to change brightness", "Swiping on the left side does nothing", s.swipeBrightness) { e.set(K.swipeBrightness, it) },
        PrefItem.Toggle("Swipe for volume", "Swipe up or down on the right side to change volume", "Swiping on the right side does nothing", s.swipeVolume) { e.set(K.swipeVolume, it) },
        PrefItem.Toggle("Swipe down to exit fullscreen", "Swiping down in the middle leaves fullscreen", "Use the button to leave fullscreen", s.swipeToDismissFullscreen) { e.set(K.swipeToDismissFullscreen, it) },
    )
}

private fun captionItems(s: AppSettings, e: SettingsEnv): List<PrefItem> = listOf(
    PrefItem.Toggle("Captions on by default", "Captions turn on when a video has them", "Turn captions on from the player", s.captionsByDefault) { e.set(K.captionsByDefault, it) },
    PrefItem.Choice("Preferred language", LANGUAGES.map { if (it.first.isEmpty()) "Same as the app" else it.second }, idx(LANGUAGES, s.captionLanguage), description = "Used when captions turn on automatically. Auto-generated captions are used if no others exist.") { e.set(K.captionLanguage, LANGUAGES[it].first) },
    run {
        val last = s.captionTranslate
        val languages = listOf("" to "Don't translate") + com.streamtube.app.ui.screens.watch.captionLanguages(last)
        PrefItem.Choice("Translate captions into", languages.map { it.second }, idx(languages, last), description = "Captions in another language are translated by Google as you watch", icon = Lucide.Languages) { e.set(K.captionTranslate, languages[it].first) }
    },
    floatChoice("Caption size", CAPTION_SIZES, s.captionScale, { if (it == 1f) "100% (default)" else tr("{0}%", (it * 100).toInt()) }) { e.set(K.captionScale, it) },
    PrefItem.Toggle("Caption background", "Captions sit on a dark box", "Captions have an outline and no box", s.captionBackground) { e.set(K.captionBackground, it) },
    PrefItem.Custom("Preview", "") { CaptionPreview(s) },
)

private fun shortsItems(s: AppSettings, e: SettingsEnv): List<PrefItem> = listOf(
    PrefItem.Toggle("Play next automatically", "The next Short plays when one ends", "Shorts loop until you swipe", s.shortsAutoAdvance) { e.set(K.shortsAutoAdvance, it) },
    PrefItem.Toggle("Full screen Shorts", "The navigation bar and system bars hide while you watch Shorts; go back to leave", "The navigation bar stays below Shorts", s.shortsFullscreen) { e.set(K.shortsFullscreen, it) },
    PrefItem.Toggle("Open Shorts in the regular player", "Shorts open like normal videos, with the seek bar and settings", "Shorts open in the vertical Shorts player", s.shortsInRegularPlayer) { e.set(K.shortsInRegularPlayer, it) },
    PrefItem.Toggle("Dislikes on Shorts", "Return YouTube Dislike counts show on Shorts", "Shorts show no dislike count", s.rydShorts, enabled = s.rydEnabled) { e.set(K.rydShorts, it) },
    PrefItem.Toggle("Hide Shorts", "Shorts are hidden from feeds and search", "Shorts are shown", s.hideShorts) { e.set(K.hideShorts, it) },
)

private fun sponsorBlockItems(s: AppSettings, e: SettingsEnv): List<PrefItem> {
    val actions = SegmentAction.entries
    val mins = listOf(0f, 1f, 2f, 3f, 5f, 10f)
    val items = mutableListOf<PrefItem>(
        PrefItem.Toggle("Enable SponsorBlock", "Segments are skipped or shown as you choose below", "SponsorBlock is off", s.sbEnabled) { e.set(K.sbEnabled, it) },
        PrefItem.Custom("About SponsorBlock", "crowdsourced") {
            Text(
                "SponsorBlock is a crowdsourced database of sponsor segments, intros and other parts of videos you may want to skip. Videos are looked up by a short hash prefix, so the server never learns what you watch.",
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp),
            )
        },
        PrefItem.Group(e.context.getString(R.string.settings_group_segments)),
    )
    SbCategory.entries.forEach { cat ->
        items += PrefItem.Choice(
            cat.label, actions.map { it.label }, actions.indexOf(s.sbAction(cat)),
            summary = s.sbAction(cat).label, description = cat.description, enabled = s.sbEnabled,
            leading = Color(cat.color),
        ) { e.scope.launch { e.c.settings.setSbAction(cat, actions[it]) } }
    }
    items += listOf(
        PrefItem.Group(e.context.getString(R.string.settings_group_behavior)),
        PrefItem.Toggle("Show skip notifications", "A message with Undo appears after a skip", "Segments are skipped silently", s.sbShowToast, enabled = s.sbEnabled) { e.set(K.sbShowToast, it) },
        PrefItem.Choice("Minimum segment duration", mins.map { if (it == 0f) "No minimum" else tr("{0} seconds", it.toInt()) }, mins.indexOf(s.sbMinDuration).coerceAtLeast(0), description = "Shorter segments are ignored.", enabled = s.sbEnabled) { e.set(K.sbMinDuration, mins[it]) },
        PrefItem.Group(e.context.getString(R.string.settings_group_contributions)),
        PrefItem.Custom("Your SponsorBlock stats", "stats time saved") { SponsorBlockStats(s, e) },
        PrefItem.Action("Private user ID", "Tap to copy. Keep it secret: it lets anyone submit as you.", Lucide.Copy) { e.copy("Private ID", s.sbUserId) },
        PrefItem.Input("Change private user ID", "", "Paste an ID from another device to keep your stats", "At least 30 characters") { v ->
            if (v.length >= 30) e.set(K.sbUserId, v) else e.actions.toast("A private ID has at least 30 characters")
        },
        PrefItem.Action("Generate a new ID", "Starts fresh stats", Lucide.RefreshCw, confirm = "Your current ID will be replaced. Copy it first if you want to keep your stats.") {
            e.set(K.sbUserId, SponsorBlock.newUserId()); e.actions.toast("New SponsorBlock ID created")
        },
        PrefItem.Input("Server", s.sbServer, s.sbServer, "https://sponsor.ajay.app") { v -> e.set(K.sbServer, v.ifBlank { AppSettings().sbServer }.trimEnd('/')) },
    )
    return items
}

private fun rydItems(s: AppSettings, e: SettingsEnv): List<PrefItem> = listOf(
    PrefItem.Toggle("Show dislikes", "Dislike counts appear next to the dislike button", "Dislike counts are hidden", s.rydEnabled) { e.set(K.rydEnabled, it) },
    PrefItem.Toggle("Show as percentage", "Dislikes show as a percentage of votes", "Dislikes show as a number", s.rydPercentage, enabled = s.rydEnabled) { e.set(K.rydPercentage, it) },
    PrefItem.Toggle("Dislikes on Shorts", "Shorts show dislike counts", "Shorts show no dislike count", s.rydShorts, enabled = s.rydEnabled) { e.set(K.rydShorts, it) },
    PrefItem.Custom("About", "returnyoutubedislike.com") {
        Text(
            "Dislike counts come from returnyoutubedislikeapi.com. They're estimated from archived data and extension users' votes, so they aren't exact.",
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 20.dp, vertical = 12.dp),
        )
    },
)

private fun deArrowItems(s: AppSettings, e: SettingsEnv): List<PrefItem> = listOf(
    PrefItem.Toggle("DeArrow titles", "Clickbait titles are replaced with community ones", "Original video titles", s.daTitles) { e.set(K.daTitles, it) },
    PrefItem.Toggle("DeArrow thumbnails", "Thumbnails are replaced with a frame from the video", "Original thumbnails", s.daThumbnails) { e.set(K.daThumbnails, it) },
    PrefItem.Group(e.context.getString(R.string.settings_group_servers)),
    PrefItem.Input("API server", s.daServer, s.daServer, "https://sponsor.ajay.app") { e.set(K.daServer, it.ifBlank { AppSettings().daServer }.trimEnd('/')) },
    PrefItem.Input("Thumbnail server", s.daThumbServer, s.daThumbServer, "https://dearrow-thumb.ajay.app") { e.set(K.daThumbServer, it.ifBlank { AppSettings().daThumbServer }.trimEnd('/')) },
)

private fun downloadItems(s: AppSettings, e: SettingsEnv): List<PrefItem> = listOf(
    PrefItem.Choice("Default quality", DL_QUALITIES.map { it.second }, qualityIndex(DL_QUALITIES, s.dlQuality), description = "Video and audio are downloaded separately and joined into one MP4.") { e.set(K.dlQuality, DL_QUALITIES[it].first) },
    PrefItem.Toggle("Audio only by default", "Downloads save just the audio (M4A)", "Downloads save video with audio", s.dlAudioOnly) { e.set(K.dlAudioOnly, it) },
    PrefItem.Toggle("Download on Wi-Fi only", "Downloads wait for an unmetered network", "Downloads use any network", s.dlWifiOnly) { e.set(K.dlWifiOnly, it) },
    PrefItem.Toggle(
        "Save to Downloads folder", "Files go to Download/Iruka, visible to other apps", "Files stay private to Iruka",
        s.dlPublicFolder, enabled = Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q,
    ) { e.set(K.dlPublicFolder, it) },
    PrefItem.Action("Open downloads", null, Lucide.ArrowRight) { e.actions.openDownloads() },
)

private fun privacyItems(s: AppSettings, e: SettingsEnv): List<PrefItem> = listOf(
    PrefItem.Group(e.context.getString(R.string.settings_group_watch_history)),
    PrefItem.Toggle("Save watch history", "Kept on this device, and in your YouTube history when signed in with the TV code", "Watch history is paused", s.saveWatchHistory) { e.set(K.saveWatchHistory, it) },
    PrefItem.Action("Clear watch history", "Removes every watched video and resume position", Lucide.Trash2, destructive = true, confirm = "All watch history will be deleted. This can't be undone.") {
        e.scope.launch { e.c.library.clearHistory(); e.actions.toast("Watch history cleared") }
    },
    PrefItem.Group(e.context.getString(R.string.settings_group_search_history)),
    PrefItem.Toggle("Save search history", "Searches are suggested again later", "Searches aren't saved", s.saveSearchHistory) { e.set(K.saveSearchHistory, it) },
    PrefItem.Action("Clear search history", null, Lucide.Trash2, destructive = true, confirm = "All saved searches will be deleted.") {
        e.scope.launch { e.c.library.clearSearches(); e.actions.toast("Search history cleared") }
    },
    PrefItem.Custom("Privacy", "account google") {
        Text(
            "Iruka has no account. Everything (subscriptions, history, playlists) stays on this device. Video pages are fetched straight from YouTube; SponsorBlock and DeArrow use hash prefixes so they don't learn what you watch.",
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 20.dp, vertical = 16.dp),
        )
    },
)

private fun backupItems(e: SettingsEnv): List<PrefItem> = listOf(
    PrefItem.Group(e.context.getString(R.string.settings_group_import)),
    PrefItem.Action("Import subscriptions", "Google Takeout CSV, NewPipe JSON, FreeTube, OPML, or an Iruka or Stream Tube backup", Lucide.Download) { e.pickImport() },
    PrefItem.Action("Restore full backup", "Subscriptions, history, playlists and settings", Lucide.RotateCcw) { e.pickRestore() },
    PrefItem.Group(e.context.getString(R.string.settings_group_export)),
    PrefItem.Action("Export subscriptions (NewPipe JSON)", "Works with NewPipe, LibreTube, Tubular and others", Lucide.Upload) { e.export(ExportKind.NewPipe) },
    PrefItem.Action("Export subscriptions (OPML)", "For RSS readers", Lucide.Upload) { e.export(ExportKind.Opml) },
    PrefItem.Action("Export subscriptions (YouTube CSV)", "The format of Google Takeout", Lucide.Upload) { e.export(ExportKind.Takeout) },
    PrefItem.Action("Export full backup", "Everything Iruka stores, in one file", Lucide.Upload) { e.export(ExportKind.Full) },
)

private fun networkItems(s: AppSettings, e: SettingsEnv): List<PrefItem> {
    val types = listOf("none" to "No proxy", "http" to "HTTP", "socks" to "SOCKS5")
    return listOf(
        PrefItem.Toggle("Use IPv4 only", "New requests use IPv4. Turn off if YouTube flags your IPv4 address", "IPv4 and IPv6 are used", s.ipv4Only) { e.set(K.ipv4Only, it) },
        PrefItem.Group(e.context.getString(R.string.settings_group_proxy)),
        PrefItem.Choice("Proxy type", types.map { it.second }, idx(types, s.proxyType)) { e.set(K.proxyType, types[it].first) },
        PrefItem.Input("Host", s.proxyHost, s.proxyHost.ifBlank { "Not set" }, "127.0.0.1", enabled = s.proxyType != "none") { e.set(K.proxyHost, it) },
        PrefItem.Input("Port", if (s.proxyPort > 0) s.proxyPort.toString() else "", if (s.proxyPort > 0) s.proxyPort.toString() else "Not set", "8080", numeric = true, enabled = s.proxyType != "none") {
            e.set(K.proxyPort, it.toIntOrNull()?.coerceIn(0, 65535) ?: 0)
        },
    )
}

private fun aboutItems(s: AppSettings, e: SettingsEnv): List<PrefItem> = listOf(
    PrefItem.Custom("Iruka", "version") { AboutHeader() },
    PrefItem.Group(e.context.getString(R.string.settings_group_updates)),
    PrefItem.Custom("App updates", "check update") { UpdateStatusRow(e) },
    PrefItem.Action("What's new", "What changed in each version", Lucide.Sparkles) { e.c.news.open() },
    PrefItem.Toggle("Tell me about new versions", "Looks when the app starts and once a day while it is closed", "Check by hand above", s.checkUpdates) { e.set(K.checkUpdates, it) },
    PrefItem.Toggle("Delete APK after installation", "Removes downloaded update APKs to save storage space", "Downloaded APKs are kept", s.deleteApkAfterInstall) { e.set(K.deleteApkAfterInstall, it) },
    PrefItem.Group(e.context.getString(R.string.settings_group_built_with)),
    PrefItem.Action("Based on Stream Tube", "by Avaneesh Inamdar (MIT)") { e.actions.openUrl("https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop") },
    PrefItem.Action("NewPipe Extractor", "Reads YouTube without the official API (GPLv3)") { e.actions.openUrl("https://github.com/TeamNewPipe/NewPipeExtractor") },
    PrefItem.Action("SponsorBlock", "sponsor.ajay.app") { e.actions.openUrl("https://sponsor.ajay.app") },
    PrefItem.Action("Return YouTube Dislike", "returnyoutubedislike.com") { e.actions.openUrl("https://returnyoutubedislike.com") },
    PrefItem.Action("DeArrow", "dearrow.ajay.app") { e.actions.openUrl("https://dearrow.ajay.app") },
    PrefItem.Action("Inter", "Font (SIL Open Font License 1.1)") { e.actions.openUrl("https://rsms.me/inter") },
    PrefItem.Action("Lucide", "Icons (ISC License)") { e.actions.openUrl("https://lucide.dev") },
    PrefItem.Action("Jetpack Compose, Media3 (ExoPlayer), Room, Coil, OkHttp", "Apache License 2.0") {},
    PrefItem.Group(e.context.getString(R.string.settings_group_reset)),
    PrefItem.Action("Reset all settings", "Subscriptions, history and playlists are kept", Lucide.RotateCcw, destructive = true, confirm = "Every setting goes back to its default. Your subscriptions, history and playlists are kept.") {
        e.scope.launch {
            val id = e.c.settings.current.sbUserId
            e.c.settings.resetAll()
            e.c.settings.set(K.sbUserId, id)
            e.actions.toast("Settings reset")
        }
    },
)

// ------------------------------------------------------------------ custom rows

@Composable
private fun AboutHeader() {
    Column(Modifier.fillMaxWidth().padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        AppLogo()
        Spacer(Modifier.height(10.dp))
        Text(tr("Version {0}", BuildConfig.VERSION_NAME), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(4.dp))
        Text(tr("A private YouTube client. No ads, no account, no tracking."), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
private fun UpdateStatusRow(e: SettingsEnv) {
    val state by e.c.updater.state.collectAsState()
    UpdateStatusRow(state, onCheck = { e.c.updater.checkForUpdate(manual = true) }, onUpdate = { e.c.updater.openDialog() })
}

@Composable
internal fun UpdateStatusRow(state: com.streamtube.app.data.update.UpdateState, onCheck: () -> Unit, onUpdate: () -> Unit) {
    val idleText = tr("Check GitHub Releases for a newer APK")
    val currentText = tr("You have the latest version ({0})", BuildConfig.VERSION_NAME)
    val subtitle = when (val st = state) {
        com.streamtube.app.data.update.UpdateState.Idle -> idleText
        com.streamtube.app.data.update.UpdateState.Checking -> tr("Checking…")
        com.streamtube.app.data.update.UpdateState.UpToDate -> currentText
        is com.streamtube.app.data.update.UpdateState.Available -> tr("Version {0} is available", st.release.version)
        is com.streamtube.app.data.update.UpdateState.Downloading -> tr("Downloading… {0}%", (st.progress * 100).toInt())
        is com.streamtube.app.data.update.UpdateState.ReadyToInstall -> tr("Version {0} ready to install", st.release.version)
        is com.streamtube.app.data.update.UpdateState.Error -> st.message
    }
    val measurer = rememberTextMeasurer()
    val labelStyle = MaterialTheme.typography.labelLarge
    val padding = ButtonDefaults.TextButtonContentPadding
    val slotWidth = with(LocalDensity.current) {
        maxOf(measurer.measure(tr("Check"), labelStyle).size.width, measurer.measure(tr("Update"), labelStyle).size.width).toDp()
    } + padding.calculateLeftPadding(androidx.compose.ui.unit.LayoutDirection.Ltr) + padding.calculateRightPadding(androidx.compose.ui.unit.LayoutDirection.Ltr)
    val actionSlot = Modifier.width(maxOf(ButtonDefaults.MinWidth, slotWidth))
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(tr("Updates"), style = MaterialTheme.typography.bodyLarge)
            BoxWithConstraints(Modifier.fillMaxWidth()) {
                val style = MaterialTheme.typography.bodyMedium
                // Reserve only the lines the resting status needs at this width and font scale.
                val lines = maxOf(
                    measurer.measure(idleText, style, constraints = constraints).lineCount,
                    measurer.measure(currentText, style, constraints = constraints).lineCount,
                )
                Text(subtitle, minLines = lines, style = style, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        Spacer(Modifier.width(12.dp))
        when (val st = state) {
            is com.streamtube.app.data.update.UpdateState.Available,
            is com.streamtube.app.data.update.UpdateState.ReadyToInstall -> {
                TextButton(onClick = onUpdate, modifier = actionSlot) { Text(tr("Update")) }
            }
            com.streamtube.app.data.update.UpdateState.Checking,
            is com.streamtube.app.data.update.UpdateState.Downloading -> {
                Box(actionSlot.height(48.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
                }
            }
            else -> {
                TextButton(onClick = onCheck, modifier = actionSlot) { Text(tr("Check")) }
            }
        }
    }
}

@Composable
private fun CaptionPreview(s: AppSettings) {
    Box(
        Modifier.padding(horizontal = 20.dp, vertical = 8.dp).fillMaxWidth().height(120.dp).clip(RoundedCornerShape(12.dp))
            .background(androidx.compose.ui.graphics.Brush.linearGradient(listOf(Color(0xFF3A4A5A), Color(0xFF1B2530)))),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Text(
            tr("Captions look like this"),
            color = Color.White,
            fontSize = MaterialTheme.typography.bodyLarge.fontSize * s.captionScale,
            style = if (s.captionBackground) MaterialTheme.typography.bodyLarge else MaterialTheme.typography.bodyLarge.copy(
                shadow = androidx.compose.ui.graphics.Shadow(Color.Black, blurRadius = 6f),
            ),
            modifier = Modifier.padding(bottom = 14.dp)
                .then(if (s.captionBackground) Modifier.background(Color.Black.copy(alpha = 0.75f)).padding(horizontal = 6.dp, vertical = 2.dp) else Modifier),
        )
    }
}

@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
private fun BlockedKeywords(s: AppSettings, e: SettingsEnv) {
    var text by rememberSaveable { mutableStateOf("") }
    fun add() {
        val k = text.trim()
        if (k.isNotEmpty()) e.set(K.blockedKeywords, s.blockedKeywords + k)
        text = ""
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp)) {
        Text(tr("Blocked keywords"), style = MaterialTheme.typography.bodyLarge)
        Text(tr("Videos whose title or channel contains one of these are hidden."), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            text, { text = it }, singleLine = true, placeholder = { Text(tr("Add a keyword")) },
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { add() }),
            trailingIcon = { TextButton(onClick = { add() }, enabled = text.isNotBlank()) { Text(tr("Add")) } },
            modifier = Modifier.fillMaxWidth(),
        )
        if (s.blockTopics) s.blockedKeywords.sorted().forEach { k -> KeywordTopic(k, s, e) }
        else if (s.blockedKeywords.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 8.dp)) {
            s.blockedKeywords.sorted().forEach { k ->
                InputChip(
                    selected = false, onClick = { e.set(K.blockedKeywords, s.blockedKeywords - k) }, label = { Text(k) },
                    trailingIcon = { Icon(Lucide.X, tr("Remove {0}", k), Modifier.size(16.dp)) },
                )
            }
        }
    }
}

/** A blocked keyword and the words that go with it, each of which can be taken out. */
@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
private fun KeywordTopic(k: String, s: AppSettings, e: SettingsEnv) {
    val learning by e.c.topics.learning.collectAsState()
    val words = remember(s.keywordTopics, k) { Topics.parse(s.keywordTopics)[Topics.key(k)]?.words.orEmpty() }
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    Column(Modifier.padding(top = 8.dp)) {
        InputChip(
            selected = false, onClick = { e.set(K.blockedKeywords, s.blockedKeywords - k) }, label = { Text(k) },
            trailingIcon = { Icon(Lucide.X, tr("Remove {0}", k), Modifier.size(16.dp)) },
        )
        if (learning == Topics.key(k)) Text(tr("Finding out what goes with it…"), style = MaterialTheme.typography.bodySmall, color = quiet)
        else if (words.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(tr("Also hides:"), Modifier.padding(vertical = 6.dp), style = MaterialTheme.typography.bodySmall, color = quiet)
            words.forEach { w ->
                Row(Modifier.clickable { e.scope.launch { e.c.topics.drop(k, w) } }.padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(w, style = MaterialTheme.typography.bodySmall, color = quiet)
                    Icon(Lucide.X, tr("Remove {0}", w), Modifier.padding(start = 3.dp).size(11.dp), tint = quiet)
                }
            }
        }
    }
}

@Composable
private fun BlockedChannels(e: SettingsEnv) {
    val blocked by e.c.library.blocked.collectAsState(emptyList())
    Column(Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
        Text(tr("Blocked channels"), style = MaterialTheme.typography.bodyLarge, modifier = Modifier.padding(horizontal = 20.dp))
        Text(
            if (blocked.isEmpty()) tr("Block channels from a video's menu or the channel page.") else tr("Their videos are hidden everywhere."),
            style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(horizontal = 20.dp),
        )
        blocked.forEach { b ->
            Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(b.name, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f).clickable { e.actions.openChannel(b.url, b.name) }.padding(vertical = 12.dp))
                TextButton(onClick = { e.scope.launch { e.c.library.unblock(b.url) } }) { Text(tr("Unblock")) }
            }
        }
    }
}

@Composable
private fun SponsorBlockStats(s: AppSettings, e: SettingsEnv) {
    var reload by remember { mutableIntStateOf(0) }
    val stats by produceState<Result<com.streamtube.app.data.services.SbUserInfo>?>(null, s.sbUserId, s.sbServer, reload) {
        value = null
        value = runCatching { e.c.sponsorBlock.userInfo(s.sbServer, s.sbUserId) }
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp)) {
        val r = stats
        when {
            s.sbUserId.isBlank() -> Text(tr("No ID yet."), style = MaterialTheme.typography.bodyMedium)
            r == null -> Row(verticalAlignment = Alignment.CenterVertically) {
                CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp); Spacer(Modifier.width(10.dp))
                Text(tr("Loading your stats…"), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            r.isFailure -> Row(verticalAlignment = Alignment.CenterVertically) {
                Text(tr("Couldn't load stats"), style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
                TextButton(onClick = { reload++ }) { Text(tr("Retry")) }
            }
            else -> {
                val u = r.getOrThrow()
                if (u.segmentCount == 0) Text(tr("No submissions yet for this ID. Segments you submit will count here."), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                else Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    StatTile(tr("Segments"), u.segmentCount.toString(), Modifier.weight(1f))
                    StatTile(tr("Skips by others"), Format.compact(LocalResources.current, u.viewCount), Modifier.weight(1f))
                    StatTile(tr("Time saved"), "${(u.minutesSaved / 60).let { if (it >= 1) "%.1f h".format(it) else "${u.minutesSaved.toInt()} min" }}", Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
private fun StatTile(label: String, value: String, modifier: Modifier) {
    Column(modifier.clip(RoundedCornerShape(12.dp)).background(StreamTubeTheme.extra.chip).padding(12.dp)) {
        Text(value, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
        Text(label, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

// ---------------------------------------------------------------- the screen

@Composable
fun SettingsScreen(category: String?) {
    val c = LocalContainer.current
    val actions = LocalActions.current
    val s = LocalSettings.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var pendingExport by remember { mutableStateOf<ExportKind?>(null) }
    var busy by remember { mutableStateOf<String?>(null) }

    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) scope.launch {
            busy = tr("Importing…")
            val msg = runCatching { importSubscriptions(c, context, uri) }.getOrElse { tr("Import failed: {0}", it.message ?: it::class.java.simpleName) }
            busy = null
            actions.toast(msg)
        }
    }
    val restoreLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) scope.launch {
            busy = tr("Restoring…")
            val msg = runCatching {
                val text = readText(context, uri)
                if (SubscriptionFormats.detect(text) != SubscriptionFormats.Format.StreamTube) error(tr("This isn't an Iruka or Stream Tube backup"))
                val r = FullBackup.restore(text, c.db, c.settings)
                tr("Restored {0} new subscriptions, {1} history entries and {2} playlists", r.subscriptions, r.history, r.playlists)
            }.getOrElse { tr("Restore failed: {0}", it.message ?: it::class.java.simpleName) }
            busy = null
            actions.toast(msg)
        }
    }
    val exportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri ->
        val kind = pendingExport
        pendingExport = null
        if (uri != null && kind != null) scope.launch {
            busy = tr("Exporting…")
            val msg = runCatching {
                val subs = c.db.subscriptions().list()
                val text = when (kind) {
                    ExportKind.NewPipe -> SubscriptionFormats.toNewPipe(subs)
                    ExportKind.Opml -> SubscriptionFormats.toOpml(subs)
                    ExportKind.Takeout -> SubscriptionFormats.toTakeoutCsv(subs)
                    ExportKind.Full -> FullBackup.export(c.db, c.settings)
                }
                withContext(Dispatchers.IO) {
                    context.contentResolver.openOutputStream(uri, "wt")!!.use { it.write(text.toByteArray()) }
                }
                if (kind == ExportKind.Full) tr("Backup saved") else tr("Exported {0} subscriptions", subs.size)
            }.getOrElse { tr("Export failed: {0}", it.message ?: it::class.java.simpleName) }
            busy = null
            actions.toast(msg)
        }
    }
    val env = SettingsEnv(
        c, actions, scope, context,
        pickImport = { importLauncher.launch(arrayOf("*/*")) },
        pickRestore = { restoreLauncher.launch(arrayOf("application/json", "*/*")) },
        export = { kind -> pendingExport = kind; exportLauncher.launch(kind.fileName) },
    )

    val categories = settingsCategories(context)
    val cat = categories.firstOrNull { it.key == category }
    Column(Modifier.fillMaxSize()) {
        if (cat == null) RootSettings(s, env, categories) else {
            BackTopBar(cat.title)
            Box(Modifier.fillMaxSize()) {
                PrefList(categoryItems(cat.key, s, env), Modifier.fillMaxSize())
                busy?.let { BusyBanner(it, Modifier.align(Alignment.BottomCenter).padding(bottom = LocalBottomSpace.current)) }
            }
        }
    }
}

@Composable
private fun BusyBanner(text: String, modifier: Modifier) {
    Row(
        modifier.padding(16.dp).clip(RoundedCornerShape(12.dp)).background(MaterialTheme.colorScheme.inverseSurface).padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp, color = MaterialTheme.colorScheme.inverseOnSurface)
        Spacer(Modifier.width(12.dp))
        Text(text, color = MaterialTheme.colorScheme.inverseOnSurface)
    }
}

@Composable
private fun RootSettings(s: AppSettings, env: SettingsEnv, categories: List<SettingsCategory>) {
    var query by rememberSaveable { mutableStateOf("") }
    BackTopBar(stringResource(R.string.settings_title))
    SearchField(query, stringResource(R.string.settings_search)) { query = it }
    AnimatedContent(query.isBlank(), transitionSpec = { fadeIn() togetherWith fadeOut() }, label = "settingsSearch") { browsing ->
        if (browsing) LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = 4.dp, bottom = LocalBottomSpace.current + 24.dp)) {
            item(key = "account") { PrefBox { AccountEntry(env) } }
            // What belongs together lies in one box.
            CATEGORY_BOXES.forEach { keys ->
                item(key = keys.first()) {
                    Spacer(Modifier.height(12.dp))
                    PrefBox {
                        categories.filter { it.key in keys }.forEach { cat ->
                            BaseRow(cat.title, cat.summary, onClick = { env.actions.openSettings(cat.key) }, leading = { CategoryIcon(cat.icon) }) {
                                Icon(Lucide.ChevronRight, null, Modifier.size(18.dp), tint = Iruka.pal.text3)
                            }
                        }
                    }
                }
            }
        } else {
            val words = query.trim().lowercase().split(' ').filter { it.isNotBlank() }
            val index = remember(categories, s, env) {
                categories.map { it to categoryItems(it.key, s, env) }
            }
            val results = index.flatMap { (cat, items) ->
                var group = ""
                items.mapNotNull { item ->
                    if (item is PrefItem.Group) {
                        group = item.title
                        null
                    } else {
                        val text = "${cat.title} $group ${item.search} ${tr(group)} ${tr(item.title)}"
                        if (words.all { text.contains(it, ignoreCase = true) }) cat to item else null
                    }
                }
            }
            if (results.isEmpty()) StateMessage(Lucide.SlidersHorizontal, stringResource(R.string.settings_empty))
            else LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = 4.dp, bottom = LocalBottomSpace.current + 24.dp)) {
                var last: SettingsCategory? = null
                results.forEachIndexed { i, (cat, item) ->
                    if (cat != last) {
                        last = cat
                        item(key = "h:${cat.key}") {
                            Text(cat.title, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.primary, fontWeight = FontWeight.SemiBold,
                                modifier = Modifier.padding(start = 20.dp, top = 18.dp, bottom = 4.dp))
                        }
                    }
                    item(key = "r:$i:${item.title}") { Column(Modifier.padding(horizontal = 4.dp)) { PrefRow(item) } }
                }
            }
        }
    }
}

private val CATEGORY_BOXES = listOf(
    listOf("look", "performance", "general"),
    listOf("content", "player", "gestures", "captions", "shorts"),
    listOf("sponsorblock", "ryd", "dearrow"),
    listOf("downloads", "privacy", "backup", "network", "about"),
)

@Composable
private fun CategoryIcon(icon: ImageVector) {
    Box(Modifier.size(38.dp).tinted(Iruka.pal.accent.copy(alpha = 0.16f), Iruka.look.corner(12f)), contentAlignment = Alignment.Center) {
        Icon(icon, null, tint = Iruka.pal.accent, modifier = Modifier.size(20.dp))
    }
}

/** The account row at the top of Settings, like ReVanced's account entry. */
@Composable
private fun AccountEntry(env: SettingsEnv) {
    val account by env.c.account.account.collectAsState(null)
    BaseRow(
        account?.name ?: stringResource(R.string.settings_sign_in),
        account?.let { listOfNotNull(it.handle, stringResource(R.string.settings_account_signed_in)).joinToString(" · ") } ?: stringResource(R.string.settings_account_signed_out),
        onClick = { env.actions.openAccount() },
        leading = {
            if (account?.avatar != null) com.streamtube.app.ui.components.Avatar(account?.avatar, 40.dp)
            else CategoryIcon(Lucide.CircleUserRound)
        },
    )
}

private suspend fun readText(context: Context, uri: Uri): String = withContext(Dispatchers.IO) {
    context.contentResolver.openInputStream(uri)!!.use { it.readBytes().toString(Charsets.UTF_8) }
}

/** Imports subscriptions from any supported file; a full backup restores just its subscriptions. */
suspend fun importSubscriptions(c: AppContainer, context: Context, uri: Uri): String {
    val text = readText(context, uri)
    val format = SubscriptionFormats.detect(text) ?: error(tr("Unrecognised file"))
    val subs = withContext(Dispatchers.Default) { SubscriptionFormats.parse(text, format) }
    if (subs.isEmpty()) return tr("No YouTube channels found in this {0} file", format.label)
    val added = c.library.importSubscriptions(subs)
    if (added > 0) c.scope.launch { runCatching { c.feed.refresh() } }
    return tr("Imported {0} new of {1} channels from {2}", added, subs.size, format.label)
}


private val SPEEDS = listOf(0.25f, 0.5f, 0.75f, 1f, 1.25f, 1.5f, 1.75f, 2f, 2.5f, 3f)
private val HOLD_SPEEDS = listOf(1.5f, 2f, 2.5f, 3f, 4f)
private val CAPTION_SIZES = listOf(0.5f, 0.75f, 1f, 1.25f, 1.5f, 1.75f, 2f)

/** A choice between fixed numbers; a stored value between two steps selects the nearest. */
private fun floatChoice(
    title: String,
    values: List<Float>,
    current: Float,
    label: (Float) -> String,
    enabled: Boolean = true,
    set: (Float) -> Unit,
) = PrefItem.Choice(
    title, values.map(label), values.indices.minBy { kotlin.math.abs(values[it] - current) }, enabled = enabled,
) { set(values[it]) }
