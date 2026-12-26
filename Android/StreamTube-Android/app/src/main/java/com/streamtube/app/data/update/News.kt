package com.streamtube.app.data.update

import android.content.Context
import com.streamtube.app.BuildConfig
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** One change, in English and Vietnamese: a title and a sentence or two. */
@Serializable
data class NewsItem(val icon: String, @SerialName("on") val platforms: List<String>, val en: List<String>, val vi: List<String>)

/** What one version brought. */
@Serializable
data class NewsVersion(val version: String, val date: String, val items: List<NewsItem>)

@Serializable
private data class NewsFile(val versions: List<NewsVersion>)

/**
 * "What's new": shown once after an update, and on request in Settings › About. The words are in
 * whats-new/whats-new.json at the top of the repository, which the desktop app reads too.
 */
class News(private val context: Context) {
    private val kept = context.getSharedPreferences("news", Context.MODE_PRIVATE)

    /** Every version up to this one that changed something on Android, newest first. */
    val versions: List<NewsVersion> by lazy {
        runCatching { parse(context.assets.open("whats-new.json").bufferedReader().use { it.readText() }, BuildConfig.VERSION_NAME) }.getOrDefault(emptyList())
    }

    private val _shown = MutableStateFlow(0)
    /** How many versions the open page tells about; 0 while it is closed. */
    val shown: StateFlow<Int> = _shown.asStateFlow()

    /** The version that was here before the last update. */
    val before: String? get() = kept.getString(HAD, null)

    /** The page about the last update, or about this version where there was none. */
    fun open(count: Int = before?.let { since(versions, it) }?.coerceAtLeast(1) ?: 1) { _shown.value = count }
    fun close() { _shown.value = 0 }

    /** Opens the page if the app was updated since the last start. */
    fun openAfterUpdate() {
        val now = plain(BuildConfig.VERSION_NAME)
        val seen = kept.getString(SEEN, null) ?: if (updatedBefore()) BEFORE else now
        if (kept.getString(SEEN, null) != now) kept.edit().putString(SEEN, now).apply()
        val count = since(versions, seen)
        if (count > 0) { kept.edit().putString(HAD, seen).apply(); open(count) }
    }

    /** Versions before this page left no note; Android knows whether this is their update. */
    private fun updatedBefore(): Boolean = runCatching {
        context.packageManager.getPackageInfo(context.packageName, 0).let { it.lastUpdateTime > it.firstInstallTime }
    }.getOrDefault(false)

    companion object {
        private const val SEEN = "seen"
        private const val HAD = "had"
        /** The last version without this page. */
        private const val BEFORE = "0.1.0"
        private val json = Json { ignoreUnknownKeys = true }

        private fun plain(version: String) = version.removeSuffix("-debug")

        internal fun parse(text: String, current: String): List<NewsVersion> = json.decodeFromString<NewsFile>(text).versions
            .map { v -> v.copy(items = v.items.filter { "android" in it.platforms }) }
            .filter { it.items.isNotEmpty() && !AppUpdater.isNewer(it.version, plain(current)) }

        /** What the versions after [had] bring, up to [newest], from the what's new file of that one. */
        internal fun ahead(text: String, had: String, newest: String): List<NewsVersion> =
            runCatching { parse(text, newest).filter { AppUpdater.isNewer(it.version, plain(had)) } }.getOrDefault(emptyList())

        /** How many of [versions] came after [seen]. */
        internal fun since(versions: List<NewsVersion>, seen: String): Int = versions.takeWhile { AppUpdater.isNewer(it.version, seen) }.size
    }
}
