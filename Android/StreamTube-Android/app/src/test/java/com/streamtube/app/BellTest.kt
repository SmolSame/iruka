package com.streamtube.app

import com.streamtube.app.data.Bell
import com.streamtube.app.data.BellLevel
import com.streamtube.app.data.Note
import com.streamtube.app.data.innertube.InnerTube
import com.streamtube.app.data.model.VideoItem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The notifications: what is news, YouTube's list of them, and the bells of the channels. */
class BellTest {
    private fun video(id: String, live: Boolean = false, upcoming: Boolean = false) = VideoItem(id, id, isLive = live, isUpcoming = upcoming)

    @Test fun aStreamIsToldOfWhenItBegins() {
        fun ids(new: List<Pair<VideoItem, Boolean>>) = new.map { it.first.id to it.second }
        // announced: in the feed already, but nothing to watch
        var streams = listOf(video("s", upcoming = true), video("old"))
        val uploads = listOf(video("s"), video("u"))
        var (new, seen) = Bell.sift(streams, uploads, null)
        assertTrue(new.isEmpty())
        // begins
        streams = listOf(video("s", live = true), video("old"))
        Bell.sift(streams, uploads, seen).let { new = it.first; seen = it.second }
        assertEquals(listOf("s" to true), ids(new))
        // and is over: neither news nor an upload
        streams = listOf(video("s"), video("old"))
        val more = listOf(video("n"), video("s"), video("u"))
        Bell.sift(streams, more, seen).let { new = it.first; seen = it.second }
        assertEquals(listOf("n" to false), ids(new))
        // a look that saw nothing at all forgets nothing
        seen = Bell.sift(emptyList(), emptyList(), seen).second
        assertTrue(Bell.sift(streams, more, seen).first.isEmpty())
    }

    @Test fun onlyWhatCameSinceIsNews() {
        assertEquals(0, Bell.news(-1, 19))
        assertEquals(2, Bell.news(19, 21))
        assertEquals(1, Bell.news(19, 1))
        assertEquals(0, Bell.news(0, 0))
    }

    @Test fun nothingIsToldTwice() {
        fun note(id: String, text: String) = Note(id = id, text = text, url = "https://www.youtube.com/watch?v=$text")
        var told = Bell.unknown(listOf(note("pinned", "a"), note("2", "b")), null).second
        // one more came, under the one YouTube keeps at the top
        val list = listOf(note("pinned", "a"), note("3", "c"), note("2", "b"))
        Bell.unknown(list, told).let { (new, now) -> assertEquals(listOf("3"), new.map { it.id }); told = now }
        // counted again though nothing came, also under another number or with another title
        assertTrue(Bell.unknown(list, told).first.isEmpty())
        assertTrue(Bell.unknown(listOf(note("9", "a"), note("3", "c, renamed")), told).first.isEmpty())
        // what left the list is still known when it is back, and the memory has an end
        told = Bell.unknown(listOf(note("4", "d")), told).second
        assertTrue(Bell.unknown(list, told).first.isEmpty())
        assertEquals(Bell.TOLD, Bell.unknown(List(Bell.TOLD) { note("n$it", "t$it") }, told).second.size)
    }

    @Test fun theListOfAnAccount() {
        fun note(id: String, end: String) = """{"notificationRenderer":{"notificationId":"$id","read":false,"shortMessage":{"simpleText":"Some Channel is live: A stream: part 2"},
            "sentTimeText":{"simpleText":"2 hours ago"},"thumbnail":{"thumbnails":[{"url":"https://yt3.ggpht.com/a"}]},"videoThumbnail":{"thumbnails":[{"url":"https://i.ytimg.com/vi/x/hq.jpg"}]},
            "navigationEndpoint":$end,"recordClickEndpoint":{"recordNotificationInteractionsEndpoint":{"serializedInteractionsRequest":"tok"}}}}"""
        val notes = Bell.parseNotes(InnerTube.parse("""{"items":[
            ${note("1", """{"watchEndpoint":{"videoId":"aaaaaaaaaaa"}}""")},${note("2", """{"reelWatchEndpoint":{"videoId":"bbbbbbbbbbb"}}""")},
            ${note("3", """{"commandMetadata":{"webCommandMetadata":{"url":"/post/xyz"}},"browseEndpoint":{}}""")},${note("4", """{"getCommentsFromInboxCommand":{"videoId":"ccccccccccc"}}""")},
            ${note("1", """{"watchEndpoint":{"videoId":"aaaaaaaaaaa"}}""")},${note("5", "{}")}]}"""))
        assertEquals(listOf("/watch?v=aaaaaaaaaaa", "/shorts/bbbbbbbbbbb", "/post/xyz", "/watch?v=ccccccccccc"), notes.map { it.url.removePrefix("https://www.youtube.com") })
        assertEquals("Some Channel is live" to "A stream: part 2", notes[0].halves())
        assertEquals("tok", notes[0].opened)
        assertTrue(notes[1].isShort)
    }

    @Test fun theBellOfAChannel() {
        fun row(image: String, on: Boolean) = """{"listItemViewModel":{"leadingImage":{"sources":[{"clientResource":{"imageName":"$image"}}]},"isSelected":$on,
            "rendererContext":{"commandContext":{"onTap":{"innertubeCommand":{"modifyChannelNotificationPreferenceEndpoint":{"params":"${image.lowercase()}"}}}}}}}"""
        val (now, set) = Bell.parseBell(InnerTube.parse("""{"header":{"subscribeButtonViewModel":{"onShowSubscriptionOptions":{"listItems":[
            ${row("NOTIFICATIONS_ACTIVE", false)},${row("NOTIFICATIONS_NONE", true)},${row("NOTIFICATIONS_OFF", false)},
            {"listItemViewModel":{"leadingImage":{"sources":[{"clientResource":{"imageName":"PERSON_MINUS"}}]}}}]}}}}"""))!!
        assertEquals(BellLevel.Some, now)
        assertEquals("notifications_active", set[BellLevel.All])
        assertEquals(3, set.size)
        assertNull(Bell.parseBell(InnerTube.parse("{}")))
    }

    @Test fun theBellsOfAllChannels() {
        fun channel(id: String, now: Int) = """{"channelRenderer":{"channelId":"$id","subscribeButton":{"subscribeButtonRenderer":{"notificationPreferenceButton":{"subscriptionNotificationToggleButtonRenderer":{"currentStateId":$now,"states":[
            {"stateId":3,"state":{"buttonRenderer":{"icon":{"iconType":"NOTIFICATIONS_NONE"}}}},{"stateId":2,"state":{"buttonRenderer":{"icon":{"iconType":"NOTIFICATIONS_ACTIVE"}}}},{"stateId":0,"state":{"buttonRenderer":{"icon":{"iconType":"NOTIFICATIONS_OFF"}}}}]}}}}}}"""
        val bells = Bell.parseBells(InnerTube.parse("""{"contents":[${channel("a", 2)},${channel("b", 3)},${channel("c", 0)},${channel("d", 9)},{"channelRenderer":{"channelId":"e"}}]}"""))
        assertEquals(mapOf("a" to BellLevel.All, "b" to BellLevel.Some, "c" to BellLevel.None), bells)
    }
}
