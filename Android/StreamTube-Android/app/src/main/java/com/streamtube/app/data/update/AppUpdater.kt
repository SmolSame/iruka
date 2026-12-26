package com.streamtube.app.data.update

import com.streamtube.app.i18n.tr
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import com.streamtube.app.BuildConfig
import com.streamtube.app.data.net.Http
import com.streamtube.app.data.prefs.SettingsRepository
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import okhttp3.Request
import java.io.File
import java.security.MessageDigest

data class AppRelease(
    val tag: String,
    val version: String,
    val name: String,
    val notes: String,
    val apkName: String,
    val apkUrl: String,
    val apkSize: Long,
    val sha256: String?,
    /** What this version and those that were skipped on the way to it bring. */
    val news: List<NewsVersion> = emptyList(),
)

sealed interface UpdateState {
    data object Idle : UpdateState
    data object Checking : UpdateState
    data object UpToDate : UpdateState
    data class Available(val release: AppRelease) : UpdateState
    data class Downloading(val release: AppRelease, val progress: Float) : UpdateState
    data class ReadyToInstall(val release: AppRelease, val file: File) : UpdateState
    data class Error(val message: String, val release: AppRelease? = null) : UpdateState
}

class AppUpdater(
    private val context: Context,
    private val scope: CoroutineScope,
    private val settings: SettingsRepository,
) {
    private val _state = MutableStateFlow<UpdateState>(UpdateState.Idle)
    val state: StateFlow<UpdateState> = _state.asStateFlow()

    private val _showDialog = MutableStateFlow(false)
    val showDialog: StateFlow<Boolean> = _showDialog.asStateFlow()

    /** What was already said: which version got its notification, and which was put off and when. */
    private val said = context.getSharedPreferences("updates", Context.MODE_PRIVATE)

    fun dismissDialog() {
        _showDialog.value = false
        (_state.value as? UpdateState.Available)?.let {
            said.edit().putString(LATER, it.release.tag).putLong(LATER_AT, System.currentTimeMillis()).apply()
        }
    }

    /** The app was opened from the notification: shows the version, looking it up again if need be. */
    fun openFromNotice() {
        if (_state.value is UpdateState.Available) openDialog() else checkForUpdate(manual = false, always = true)
    }

    /** For the daily look while the app is closed: a new version nobody was told about yet. */
    suspend fun lookWhileClosed(): AppRelease? {
        if (BuildConfig.DEBUG || !settings.current.checkUpdates) return null
        val release = withContext(Dispatchers.IO) { fetchLatestAndroidRelease() }.getOrNull() ?: return null
        if (said.getString(NOTIFIED, null) == release.tag || said.getString(LATER, null) == release.tag) return null
        said.edit().putString(NOTIFIED, release.tag).apply()
        return release
    }

    fun openDialog() {
        _showDialog.value = true
    }

    fun cleanupDownloadedApks() {
        if (!settings.current.deleteApkAfterInstall) return
        scope.launch(Dispatchers.IO) {
            runCatching {
                val dir = File(context.filesDir, "updates")
                if (dir.exists()) dir.deleteRecursively()
            }
        }
    }

    /** Looks for a new version. Unless [manual] or [always], one that was put off comes back only after a few days. */
    fun checkForUpdate(manual: Boolean, always: Boolean = manual) {
        if (_state.value is UpdateState.Checking || _state.value is UpdateState.Downloading) return
        // A debug build ("0.1.0-debug", io.github.smolsame.iruka.debug) can't update itself: "-debug" reads
        // as older than the release of the same version, and the release APK installs as a second app.
        if (BuildConfig.DEBUG) {
            _state.value = if (manual) UpdateState.Error(tr("Debug builds don't update themselves")) else UpdateState.Idle
            return
        }
        _state.value = UpdateState.Checking
        scope.launch {
            val result = withContext(Dispatchers.IO) { fetchLatestAndroidRelease() }
            result.fold(
                onSuccess = { release ->
                    if (release != null) {
                        _state.value = UpdateState.Available(release)
                        UpdateNotice.clear(context)
                        val putOff = said.getString(LATER, null) == release.tag && System.currentTimeMillis() - said.getLong(LATER_AT, 0) < ASK_AGAIN
                        if (always || !putOff) _showDialog.value = true
                    } else {
                        _state.value = UpdateState.UpToDate
                    }
                },
                onFailure = { e ->
                    _state.value = if (manual) UpdateState.Error(e.message ?: tr("Could not check for updates")) else UpdateState.Idle
                },
            )
        }
    }

    fun downloadAndInstall(release: AppRelease) {
        if (_state.value is UpdateState.Downloading) return
        _state.value = UpdateState.Downloading(release, 0f)
        scope.launch {
            val result = withContext(Dispatchers.IO) { downloadVerifiedApk(release) }
            result.fold(
                onSuccess = { file ->
                    _state.value = UpdateState.ReadyToInstall(release, file)
                    launchInstaller(file)
                },
                onFailure = { e ->
                    _state.value = UpdateState.Error(e.message ?: tr("Update download failed"), release)
                },
            )
        }
    }

    fun launchInstaller(file: File): Boolean {
        if (!file.exists()) return false
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !context.packageManager.canRequestPackageInstalls()) {
            val permIntent = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES).apply {
                data = Uri.parse("package:${context.packageName}")
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(permIntent)
            return false
        }
        val uri = FileProvider.getUriForFile(context, "${BuildConfig.APPLICATION_ID}.files", file)
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(intent)
        return true
    }

    private fun fetchLatestAndroidRelease(): Result<AppRelease?> = runCatching {
        val req = Request.Builder()
            .url("https://api.github.com/repos/$REPO/releases?per_page=15")
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", Http.BROWSER_UA)
            .build()
        val body = Http.client.newCall(req).execute().use { resp ->
            // No repository or no release yet: nothing to update to.
            if (resp.code == 404) return@runCatching null
            if (!resp.isSuccessful) error("GitHub returned HTTP ${resp.code}")
            resp.body.string()
        }
        newestRelease(body, BuildConfig.VERSION_NAME)?.let { (release, sumsUrl) ->
            if (release.sha256 == null && sumsUrl != null) release.copy(sha256 = fetchSha256FromSums(sumsUrl, release.apkName)) else release
        }?.let { it.copy(news = fetchNews(it)) }
    }

    /** The changes as that version tells them, in the interface's language. */
    private fun fetchNews(release: AppRelease): List<NewsVersion> = runCatching {
        val req = Request.Builder().url("https://raw.githubusercontent.com/$REPO/${release.tag}/whats-new/whats-new.json").header("User-Agent", Http.BROWSER_UA).build()
        val text = Http.client.newCall(req).execute().use { r -> if (r.isSuccessful) r.body.string() else "" }
        News.ahead(text, BuildConfig.VERSION_NAME, release.version)
    }.getOrDefault(emptyList())

    private fun fetchSha256FromSums(sumsUrl: String, targetName: String): String? = runCatching {
        val req = Request.Builder().url(sumsUrl).header("User-Agent", Http.BROWSER_UA).build()
        val text = Http.client.newCall(req).execute().use { r -> if (r.isSuccessful) r.body.string() else "" }
        sha256FromSums(text, targetName)
    }.getOrNull()

    private fun downloadVerifiedApk(release: AppRelease): Result<File> = runCatching {
        val dir = File(context.filesDir, "updates").apply {
            if (exists()) deleteRecursively()
            mkdirs()
        }
        val dest = File(dir, release.apkName)
        val req = Request.Builder()
            .url(release.apkUrl)
            .header("User-Agent", Http.BROWSER_UA)
            .build()
        Http.mediaClient.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) error("Download failed (HTTP ${resp.code})")
            val body = resp.body
            val total = body.contentLength().takeIf { it > 0 } ?: release.apkSize
            val digest = MessageDigest.getInstance("SHA-256")
            var written = 0L
            body.byteStream().use { input ->
                dest.outputStream().use { output ->
                    val buf = ByteArray(64 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n <= 0) break
                        output.write(buf, 0, n)
                        digest.update(buf, 0, n)
                        written += n
                        if (total > 0) {
                            _state.value = UpdateState.Downloading(release, (written.toFloat() / total).coerceIn(0f, 1f))
                        }
                    }
                }
            }
            if (release.apkSize > 0 && dest.length() != release.apkSize) {
                dest.delete()
                error("Downloaded APK is incomplete")
            }
            val expected = release.sha256 ?: run {
                dest.delete()
                error("Missing SHA-256 checksum for APK")
            }
            val actual = digest.digest().joinToString("") { "%02x".format(it) }
            if (actual != expected) {
                dest.delete()
                error("APK checksum verification failed")
            }
        }
        dest
    }

    companion object {
        private const val REPO = "SmolSame/iruka"
        private const val NOTIFIED = "notified"
        private const val LATER = "later"
        private const val LATER_AT = "later_at"
        private const val ASK_AGAIN = 3 * 24 * 3600_000L
        private const val FILES = "https://github.com/$REPO/releases/download/"
        private val APK_NAME = Regex("""Iruka-Android-(\d+\.\d+\.\d+(?:-[A-Za-z0-9.]+)?)\.apk""")
        private val json = Json { ignoreUnknownKeys = true }

        /**
         * The newest release in GitHub's list with an Android APK above [current], and where its
         * SHA256SUMS.txt is. A release holds the desktop's files too; those are left alone.
         */
        internal fun newestRelease(body: String, current: String): Pair<AppRelease, String?>? {
            var best: Pair<AppRelease, String?>? = null
            for (item in json.parseToJsonElement(body).jsonArray) {
                val obj = item.jsonObject
                if (obj["draft"]?.jsonPrimitive?.booleanOrNull == true) continue
                val tag = obj["tag_name"]?.jsonPrimitive?.contentOrNull ?: continue
                val assets = obj["assets"] as? JsonArray ?: continue
                val release = pickApkAsset(tag, obj, assets) ?: continue
                if (!isNewer(release.version, current)) continue
                if (best == null || isNewer(release.version, best.first.version)) best = release to sumsUrl(assets)
            }
            return best
        }

        private fun pickApkAsset(tag: String, releaseObj: JsonObject, assets: JsonArray): AppRelease? {
            for (a in assets) {
                val obj = a.jsonObject
                val name = obj["name"]?.jsonPrimitive?.contentOrNull ?: continue
                val version = extractApkVersion(name) ?: continue
                val url = obj["browser_download_url"]?.jsonPrimitive?.contentOrNull ?: continue
                if (!url.startsWith(FILES)) continue
                return AppRelease(
                    tag = tag,
                    version = version,
                    name = releaseObj["name"]?.jsonPrimitive?.contentOrNull?.takeIf { it.isNotBlank() } ?: tag,
                    notes = releaseObj["body"]?.jsonPrimitive?.contentOrNull.orEmpty(),
                    apkName = name,
                    apkUrl = url,
                    apkSize = obj["size"]?.jsonPrimitive?.longOrNull ?: 0L,
                    sha256 = obj["digest"]?.jsonPrimitive?.contentOrNull?.removePrefix("sha256:")?.let(::cleanSha256),
                )
            }
            return null
        }

        private fun sumsUrl(assets: JsonArray): String? = assets.firstNotNullOfOrNull { a ->
            val o = a.jsonObject
            o["browser_download_url"]?.jsonPrimitive?.contentOrNull
                ?.takeIf { o["name"]?.jsonPrimitive?.contentOrNull == "SHA256SUMS.txt" && it.startsWith(FILES) }
        }

        internal fun sha256FromSums(text: String, targetName: String): String? = text.lineSequence()
            .map { it.trim().split(Regex("\\s+"), limit = 2) }
            .firstOrNull { it.size == 2 && it[1].trimStart('*') == targetName }
            ?.let { cleanSha256(it[0]) }

        private fun cleanSha256(s: String): String? =
            s.lowercase().takeIf { it.length == 64 && it.all { c -> c in '0'..'9' || c in 'a'..'f' } }

        /** Release notes as plain text: GitHub's Markdown without its marks, title and download line. */
        internal fun plainNotes(markdown: String): String = markdown.lines()
            .map { it.trim() }
            .filterNot { it.startsWith("## ") || it.startsWith("Download **") || it.startsWith("|") }
            .joinToString("\n") { line ->
                line.replace(Regex("^#+ "), "").replace(Regex("^[-*] "), "• ")
                    .replace("**", "").replace("`", "")
                    .replace(Regex("\\[([^\\]]+)]\\([^)]+\\)"), "$1")
            }
            .replace(Regex("\n{2,}"), "\n").trim()

        /** The version in "Iruka-Android-<version>.apk", or null for any other file. */
        internal fun extractApkVersion(fileName: String): String? = APK_NAME.matchEntire(fileName)?.groupValues?.get(1)

        internal fun isNewer(remote: String, current: String): Boolean = compareVersions(remote, current) > 0

        internal fun compareVersions(a: String, b: String): Int {
            val pa = parseVersion(a)
            val pb = parseVersion(b)
            for (i in pa.indices) {
                val c = pa[i].compareTo(pb[i])
                if (c != 0) return c
            }
            return 0
        }

        private fun parseVersion(v: String): LongArray {
            val clean = v.trim().trimStart('v', 'V')
            val parts = clean.split('-', limit = 2)
            val nums = parts[0].split('.').map { it.toLongOrNull() ?: 0L }
            val pre = parts.getOrNull(1)?.lowercase().orEmpty()
            val stage = when {
                pre.isEmpty() -> 9L
                pre.startsWith("rc") -> 3L
                pre.startsWith("beta") -> 2L
                pre.startsWith("alpha") -> 1L
                else -> 0L
            }
            val preNum = pre.filter { it.isDigit() }.toLongOrNull() ?: 0L
            return longArrayOf(
                nums.getOrElse(0) { 0L },
                nums.getOrElse(1) { 0L },
                nums.getOrElse(2) { 0L },
                stage,
                preNum,
            )
        }
    }
}
