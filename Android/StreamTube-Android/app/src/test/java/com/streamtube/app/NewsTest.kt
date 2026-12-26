package com.streamtube.app

import com.streamtube.app.data.update.News
import com.streamtube.app.data.model.thumbnailOf
import com.streamtube.app.player.bufferSeconds
import com.streamtube.app.ui.components.NEWS_ICONS
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** What's new, read from the file both apps share. */
class NewsTest {
    private val text = File("../../../whats-new/whats-new.json").readText()

    /** Not always about Android: a version that only changed the desktop app opens no page here. */
    @Test fun thisVersionHasItsNotes() {
        assertTrue("\"version\": \"${BuildConfig.VERSION_NAME.removeSuffix("-debug")}\"" in text)
    }

    @Test fun everyChangeHasItsWordsAndAnIconTheAppKnows() {
        News.parse(text, "999.0.0").flatMap { it.items }.forEach {
            assertEquals(it.en.toString(), 2, it.en.size)
            assertEquals(it.en.toString(), 2, it.vi.size)
            assertTrue(it.icon, it.icon in NEWS_ICONS)
        }
    }

    @Test fun thumbnailsFollowTheChosenSize() {
        val given = "https://i.ytimg.com/vi/aqz-KE-bpKQ/hq720.jpg?sqp=abc&rs=x"
        assertEquals("https://i.ytimg.com/vi/aqz-KE-bpKQ/mqdefault.jpg", thumbnailOf(given, "small"))
        assertEquals(given, thumbnailOf(given, "medium"))
        assertEquals("https://i.ytimg.com/vi/aqz-KE-bpKQ/maxresdefault.jpg", thumbnailOf(given, "sharp"))
        // Live pictures change, creators' test pictures and other sites' have one size only.
        for (own in listOf("https://i.ytimg.com/vi/aqz-KE-bpKQ/hq720_live.jpg", "https://i.ytimg.com/vi/aqz-KE-bpKQ/hq720_custom_2.jpg", "https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID=x", "/data/x.jpg"))
            assertEquals(own, thumbnailOf(own, "small"))
        assertEquals(null, thumbnailOf(null, "small"))
    }

    @Test fun theBufferSettingHasRoomBetweenStartAndStop() {
        for (kind in listOf("short", "medium", "long")) bufferSeconds(kind).let { (from, to) -> assertTrue(kind, from in 5 until to) }
    }

    @Test fun tellsAboutTheVersionsSinceTheLastLook() {
        val all = News.parse(text, "0.2.0")
        assertEquals(1, News.since(all, "0.1.0"))
        assertEquals(0, News.since(all, "0.2.0"))
        assertEquals(0, News.since(all, "0.3.0"))
        // Notes for a version that isn't installed yet stay hidden.
        assertTrue(News.parse(text, "0.1.0").all { it.version == "0.1.0" })
    }

    @Test fun anUpdateOverSeveralVersionsTellsOfAllOfThem() {
        val file = """{"versions":[${listOf("0.3.0", "0.2.2", "0.2.1", "0.2.0").joinToString(",") { """{"version":"$it","date":"2026-12-27","items":[{"icon":"zap","on":["android"],"en":["a","b"],"vi":["a","b"]}]}""" }}]}"""
        assertEquals(listOf("0.2.2", "0.2.1"), News.ahead(file, "0.2.0", "0.2.2").map { it.version })
        assertEquals(listOf("0.3.0"), News.ahead(file, "0.2.2-debug", "0.3.0").map { it.version })
        // a page from the network that is no what's new file
        assertTrue(News.ahead("404: Not Found", "0.2.0", "0.3.0").isEmpty())
    }
}
