package com.streamtube.app.ui.screens.settings

import com.streamtube.app.ui.icons.Lucide
import androidx.compose.ui.graphics.vector.ImageVector

/**
 * Every setting gets an icon, as in ReVanced's settings. The first rule whose words appear in the
 * title wins, so specific rules come before general ones.
 */
private val RULES: List<Pair<List<String>, () -> ImageVector>> = listOf(
    listOf("dislikes on") to { Lucide.ThumbsDown },
    listOf("server", "host") to { Lucide.Server },
    listOf("pure black") to { Lucide.Contrast },
    listOf("material you") to { Lucide.Wallpaper },
    listOf("theme") to { Lucide.Moon },
    listOf("rounded") to { Lucide.SquareRoundCorner },
    listOf("start page") to { Lucide.House },
    listOf("grid") to { Lucide.LayoutGrid },
    listOf("navigation bar") to { Lucide.Tag },
    listOf("caption size") to { Lucide.ALargeSmall },
    listOf("caption", "captions") to { Lucide.Captions },
    listOf("language") to { Lucide.Languages },
    listOf("region") to { Lucide.Globe },
    listOf("home feed") to { Lucide.Layers },
    listOf("explore") to { Lucide.Compass },
    listOf("shorts") to { Lucide.Zap },
    listOf("live") to { Lucide.Radio },
    listOf("upcoming") to { Lucide.CalendarClock },
    listOf("watched") to { Lucide.EyeOff },
    listOf("avatar") to { Lucide.CircleUserRound },
    listOf("view count") to { Lucide.Eye },
    listOf("subscriber") to { Lucide.UsersRound },
    listOf("comment") to { Lucide.MessageSquareText },
    listOf("related") to { Lucide.SquarePlay },
    listOf("description") to { Lucide.FileText },
    listOf("chapter") to { Lucide.Bookmark },
    listOf("seek bar preview", "dearrow thumbnails", "thumbnail") to { Lucide.Image },
    listOf("dearrow titles", "title") to { Lucide.Type },
    listOf("codec") to { Lucide.Cpu },
    listOf("hold") to { Lucide.FastForward },
    listOf("speed") to { Lucide.Gauge },
    listOf("audio only", "background") to { Lucide.Headphones },
    listOf("original audio") to { Lucide.MicVocal },
    listOf("wi-fi only") to { Lucide.Wifi },
    listOf("quality") to { Lucide.Sparkles },
    listOf("autoplay", "play next") to { Lucide.SkipForward },
    listOf("picture-in-picture") to { Lucide.PictureInPicture2 },
    listOf("resume") to { Lucide.ArchiveRestore },
    listOf("loop") to { Lucide.Repeat },
    listOf("rotate") to { Lucide.RotateCwSquare },
    listOf("hide controls", "minimum segment") to { Lucide.Timer },
    listOf("double-tap") to { Lucide.Pointer },
    listOf("brightness") to { Lucide.SunMedium },
    listOf("volume") to { Lucide.Volume2 },
    listOf("swipe down") to { Lucide.ArrowDownToLine },
    listOf("percentage") to { Lucide.Percent },
    listOf("dislike") to { Lucide.ThumbsDown },
    listOf("notification") to { Lucide.Bell },
    listOf("generate") to { Lucide.RefreshCw },
    listOf("user id") to { Lucide.KeyRound },
    listOf("stats") to { Lucide.ChartColumn },
    listOf("enable sponsorblock") to { Lucide.Ban },
    listOf("port") to { Lucide.EthernetPort },
    listOf("proxy") to { Lucide.GlobeLock },
    listOf("ipv4") to { Lucide.Network },
    listOf("open downloads") to { Lucide.FolderOpen },
    listOf("clear") to { Lucide.BrushCleaning },
    listOf("search history") to { Lucide.Search },
    listOf("watch history") to { Lucide.History },
    listOf("restore") to { Lucide.ArchiveRestore },
    listOf("full backup") to { Lucide.CloudUpload },
    listOf("export") to { Lucide.Upload },
    listOf("import") to { Lucide.Download },
    listOf("reset") to { Lucide.RotateCcw },
    listOf("privacy") to { Lucide.ShieldCheck },
    listOf("preview") to { Lucide.ScanEye },
    listOf("newpipe", "jetpack", "library", "libraries") to { Lucide.CodeXml },
    listOf("about", "based on", "iruka", "version") to { Lucide.Info },
)

/** The icon for a settings row with this title. */
fun settingIcon(title: String): ImageVector {
    val t = title.lowercase()
    return RULES.firstOrNull { (words, _) -> words.any { it in t } }?.second?.invoke() ?: Lucide.SlidersHorizontal
}
