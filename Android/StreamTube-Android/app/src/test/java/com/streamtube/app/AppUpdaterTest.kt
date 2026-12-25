package com.streamtube.app

import com.streamtube.app.data.update.AppUpdater
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AppUpdaterTest {
    private val sha = "0123456789abcdef".repeat(4)

    private fun asset(name: String, tag: String, repo: String = "SmolSame/iruka", digest: String? = "sha256:$sha") =
        """{"name":"$name","size":10,"digest":${digest?.let { "\"$it\"" }},"browser_download_url":"https://github.com/$repo/releases/download/$tag/$name"}"""

    private fun release(tag: String, vararg assets: String, draft: Boolean = false) =
        """{"tag_name":"$tag","name":null,"body":null,"draft":$draft,"assets":[${assets.joinToString(",")}]}"""

    private fun newest(current: String, vararg releases: String) = AppUpdater.newestRelease("[${releases.joinToString(",")}]", current)

    @Test
    fun extractsVersionFromApkName() {
        assertEquals("0.1.0", AppUpdater.extractApkVersion("Iruka-Android-0.1.0.apk"))
        assertEquals("1.2.3-beta.1", AppUpdater.extractApkVersion("Iruka-Android-1.2.3-beta.1.apk"))
        assertNull(AppUpdater.extractApkVersion("Iruka-Android.apk"))
        assertNull(AppUpdater.extractApkVersion("StreamTube-Android-1.2.4.apk"))
        assertNull(AppUpdater.extractApkVersion("Iruka-0.2.0-linux-x86_64.tar.gz"))
        assertNull(AppUpdater.extractApkVersion("../Iruka-Android-0.2.0.apk"))
    }

    @Test
    fun findsTheApkAmongTheDesktopFiles() {
        val (found, sums) = newest(
            "0.1.0",
            release("v0.1.0", asset("Iruka-Android-0.1.0.apk", "v0.1.0")),
            release(
                "v0.2.0", asset("Iruka-0.2.0-linux-x86_64.tar.gz", "v0.2.0"), asset("Iruka-Setup-0.2.0.exe", "v0.2.0"),
                asset("Iruka-Android-0.2.0.apk", "v0.2.0"), asset("SHA256SUMS.txt", "v0.2.0"),
            ),
        )!!
        assertEquals("0.2.0", found.version)
        assertEquals("Iruka-Android-0.2.0.apk", found.apkName)
        assertEquals("https://github.com/SmolSame/iruka/releases/download/v0.2.0/Iruka-Android-0.2.0.apk", found.apkUrl)
        assertEquals(sha, found.sha256)
        assertEquals("v0.2.0", found.name)
        assertEquals("", found.notes)
        assertEquals("https://github.com/SmolSame/iruka/releases/download/v0.2.0/SHA256SUMS.txt", sums)
    }

    @Test
    fun staysQuietWithoutANewerApk() {
        assertNull(newest("0.1.0"))
        assertNull(newest("0.1.0", release("v0.1.0", asset("Iruka-Android-0.1.0.apk", "v0.1.0"))))
        assertNull(newest("0.1.0", release("v0.2.0", asset("Iruka-Setup-0.2.0.exe", "v0.2.0"))))
        assertNull(newest("0.1.0", release("v0.2.0", asset("Iruka-Android-0.2.0.apk", "v0.2.0"), draft = true)))
    }

    @Test
    fun streamTubeReleasesAreNotOurs() {
        val theirs = "Avaneesh-Inamdar/Stream-Tube-Desktop"
        assertNull(newest("0.1.0", release("android-v1.2.4", asset("StreamTube-Android-1.2.4.apk", "android-v1.2.4", theirs))))
        assertNull(newest("0.1.0", release("v1.2.4", asset("StreamTube-Android-1.2.4.apk", "v1.2.4"))))
        assertNull(newest("0.1.0", release("v1.2.4", asset("Iruka-Android-1.2.4.apk", "v1.2.4", theirs))))
    }

    @Test
    fun readsTheChecksumFile() {
        val sums = "${"f".repeat(64)}  Iruka-Setup-0.2.0.exe\n${sha.uppercase()} *Iruka-Android-0.2.0.apk\nbad  Iruka-Android-0.3.0.apk\n"
        assertEquals(sha, AppUpdater.sha256FromSums(sums, "Iruka-Android-0.2.0.apk"))
        assertNull(AppUpdater.sha256FromSums(sums, "Iruka-Android-0.3.0.apk"))
        assertNull(AppUpdater.sha256FromSums(sums, "Iruka-Android-0.4.0.apk"))
        assertNull(newest("0.1.0", release("v0.2.0", asset("Iruka-Android-0.2.0.apk", "v0.2.0", digest = null)))!!.first.sha256)
    }

    @Test
    fun releaseNotesReadAsPlainText() {
        val notes = "## Iruka for Android 0.2.0\n\nDownload **Iruka-Android-0.2.0.apk** below.\n\n### Fixed\n- **Captions** work (`vtt`, [#659](https://example.com)).\n"
        assertEquals("Fixed\n• Captions work (vtt, #659).", AppUpdater.plainNotes(notes))
    }

    @Test
    fun comparesVersionsProperly() {
        assertTrue(AppUpdater.isNewer("1.0.1", "1.0.0"))
        assertTrue(AppUpdater.isNewer("v1.1.0", "1.0.0"))
        assertTrue(AppUpdater.isNewer("1.0.0", "1.0.0-beta.1"))
        assertFalse(AppUpdater.isNewer("1.0.0", "1.0.0"))
        assertFalse(AppUpdater.isNewer("1.0.0-alpha", "1.0.0"))
    }
}
