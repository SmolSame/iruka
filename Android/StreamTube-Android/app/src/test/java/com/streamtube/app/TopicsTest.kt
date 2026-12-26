package com.streamtube.app

import com.streamtube.app.data.ContentFilter
import com.streamtube.app.data.Topic
import com.streamtube.app.data.Topics
import com.streamtube.app.data.model.VideoItem
import com.streamtube.app.data.prefs.AppSettings
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Blocking what a keyword stands for; the same cases as the desktop app's src/topics.rs. */
class TopicsTest {
    private val common = Topics.Common(File("../../../topics/common.tsv").readText())
    private fun v(id: String, title: String, channel: String = "UCa") = VideoItem(id, title, channelUrl = channel)

    @Test fun aTopicIsFoundWithoutItsKeywordAndWordsOnlyCountWhole() {
        val t = Topic(listOf("blackpink", "dona", "에스파"), setOf("UCk"), setOf("seen"))
        val s = AppSettings(blockedKeywords = setOf("Kpop"), keywordTopics = Json.encodeToString(mapOf("kpop" to t)))
        fun shown(x: VideoItem, on: Boolean = true) = ContentFilter(s.copy(blockTopics = on), emptySet(), emptySet()).allowsVideo(x)
        assertFalse(shown(v("1", "BLACKPINK - 'Shut Down' M/V")))
        assertFalse(shown(v("2", "aespa 에스파의 하루")))
        assertFalse(shown(v("3", "A quiet day", "UCk")))
        assertFalse(shown(v("seen", "A quiet day")))
        assertFalse(shown(v("4", "Best KPOP of the year"), on = false))
        assertTrue(shown(v("1", "BLACKPINK - 'Shut Down' M/V"), on = false))
        assertTrue(shown(v("5", "Donald Duck")))
        assertTrue(shown(v("6", "A quiet day")))
    }

    @Test fun aShortKeywordIsAWordOfItsOwn() {
        fun says(t: String) = Topics.Seen(v("1", t)).says("ai")
        assertTrue(says("The AI race") && says("AI: what now?"))
        assertFalse(says("What she said again"))
        assertTrue(Topics.Seen(v("1", "Reactions")).says("react"))
    }

    @Test fun namesBelongAndOrdinaryWordsDoNot() {
        fun ok(g: String, says: Float, same: Int) = Topics.belongs(common.commonness(g), says, same)
        assertTrue(ok("aespa", 0f, 9) && ok("tsaritsa", 0.7f, 9) && ok("zibai", 0.6f, 1))
        assertFalse(ok("weapons", 0f, 0) || ok("chicken", 0.1f, 4) || ok("highlights", 0.2f, 5))
    }

    @Test fun whatWasFoundDecides() {
        val same = (0 until 12).map { v("a$it", "TWICE dance", if (it < 4) "UCtwice" else "UCx") }
        val other = (0 until 12).map { v("b$it", "fried chicken", "UCfood") }
        val away = (0 until 12).map { v("c$it", "kpop idols eat", "UCy") }
        val t = Topics.conclude("kpop", listOf(v("k", "kpop mix", "UCz")), listOf(Topics.Found("twice", same, same), Topics.Found("fried", other, away)), common)
        assertEquals(listOf("twice"), t.words)
        assertEquals(setOf("UCtwice", "UCx"), t.channels)
        assertEquals(setOf("k"), t.videos)
    }

    @Test fun completionsGiveNamesToTry() {
        assertEquals(listOf("aespa"), Topics.toTry("kpop", emptyList(), listOf(listOf("kpop aespa", "kpop", "genshin a"), listOf("kpop music")), common))
    }
}
