package com.streamtube.app

import com.streamtube.app.data.innertube.ChatRole
import com.streamtube.app.data.innertube.InnerTube
import com.streamtube.app.data.innertube.LiveChat
import com.streamtube.app.data.innertube.ChatEmoji
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Live chat: the chat tokens of a watch page, a poll's messages, and the send token. */
class LiveChatTest {
    @Test fun tokensComeFromALiveStreamOnly() {
        val live = InnerTube.parse("""{"contents":{"liveChatRenderer":{"continuations":[{"reloadContinuationData":{"continuation":"0ofMyAN0ggEMCAQYAA"}}]}}}""")
        val t = LiveChat.tokensFrom(live)!!
        assertEquals("0ofMyAN0ggEMCAQYAA", t.top)
        assertEquals("0ofMyAN0ggEMCAEYAA", t.all)
        val replay = InnerTube.parse("""{"liveChatRenderer":{"isReplay":true,"continuations":[{"reloadContinuationData":{"continuation":"x"}}]}}""")
        assertNull(LiveChat.tokensFrom(replay))
    }

    @Test fun pollParsesMessagesRolesAndNextToken() {
        val r = InnerTube.parse(
            """{"continuationContents":{"liveChatContinuation":{
              "continuations":[{"timedContinuationData":{"continuation":"next1","timeoutMs":3000}}],
              "actions":[
                {"addChatItemAction":{"item":{"liveChatTextMessageRenderer":{"id":"a","authorName":{"simpleText":"Mod"},
                  "message":{"runs":[{"text":"hi "},{"emoji":{"emojiId":"😀"}},{"emoji":{"isCustomEmoji":true,"shortcuts":[":yt:"],"image":{"thumbnails":[{"url":"https://yt3.ggpht.com/yt=w24-h24"}]}}}]},
                  "authorBadges":[{"liveChatAuthorBadgeRenderer":{"icon":{"iconType":"MODERATOR"}}}]}}}},
                {"addChatItemAction":{"item":{"liveChatPaidMessageRenderer":{"id":"b","authorName":{"simpleText":"Fan"},
                  "purchaseAmountText":{"simpleText":"₹100.00"},"message":{"runs":[{"text":"great stream"}]}}}}},
                {"addChatItemAction":{"item":{"liveChatViewerEngagementMessageRenderer":{"id":"c"}}}}
              ]}}}"""
        )
        val b = LiveChat.parse(r)
        assertEquals(2, b.messages.size)
        assertEquals("hi 😀:yt:", b.messages[0].text)
        assertEquals(ChatRole.Moderator, b.messages[0].role)
        assertEquals(mapOf(":yt:" to "https://yt3.ggpht.com/yt=w24-h24"), b.messages[0].emojis)
        assertEquals("₹100.00", b.messages[1].paid)
        assertEquals("next1", b.next)
        assertEquals(3000L, b.timeoutMs)
    }

    @Test fun tokensCarryTheSendParamsAndTheStreamsChannel() {
        val r = InnerTube.parse(
            """{"contents":{"twoColumnWatchNextResults":{"results":{"results":{"contents":[
              {"videoSecondaryInfoRenderer":{"owner":{"videoOwnerRenderer":{"navigationEndpoint":{"browseEndpoint":{"browseId":"UCabc"}}}}}}]}}},
              "conversationBar":{"liveChatRenderer":{
                "continuations":[{"reloadContinuationData":{"continuation":"0ofMyAN0ggEMCAQYAA"}}],
                "actionPanel":{"liveChatMessageInputRenderer":{"sendButton":{"buttonRenderer":{"serviceEndpoint":{"sendLiveChatMessageEndpoint":{"params":"P1"}}}}}}}}}}"""
        )
        val t = LiveChat.tokensFrom(r)!!
        assertEquals("P1", t.sendParams)
        assertEquals("UCabc", t.channelId)
        // a handle-only owner has no channel id to send with
        assertNull(LiveChat.channelIdFrom(InnerTube.parse("""{"videoOwnerRenderer":{"navigationEndpoint":{"browseEndpoint":{"browseId":"@x"}}}}""")))
    }

    @Test fun sendParamsMatchTheDesktopApp() {
        assertEquals(
            "Q2lrcUp3b1lWVU4xUVZoR2EyZHpkekZNTjNoaFEyWnVaRFZLU2s5M0VndHFaa3RtVUdaNVNsSmtheEFCR0FRJTNE",
            LiveChat.sendParams("UCuAXFkgsw1L7xaCfnd5JJOw", "jfKfPfyJRdk"),
        )
    }

    @Test fun theEmojisOfAChat() {
        fun e(id: String, code: String, locked: Boolean) = """{"emojiId":"$id","shortcuts":["$code"],"isLocked":$locked,"image":{"thumbnails":[{"url":"https://yt3.ggpht.com/$code=w24-h24"}]}}"""
        fun group(title: String, vararg ids: String) = """{"emojiPickerCategoryRenderer":{"title":{"simpleText":"$title"},"emojiIds":[${ids.joinToString(",") { "\"$it\"" }}]}}"""
        val groups = LiveChat.parseEmojis(InnerTube.parse("""{"emojis":[${e("UC/1", ":_a:", true)},${e("yt/1", ":yt:", false)}],
            "actionPanel":{"liveChatMessageInputRenderer":{"pickers":[{"emojiPickerRenderer":{"categories":[${group("Members", "UC/1", "gone")},${group("YouTube", "yt/1")},${group("Empty", "😀")}]}}]}}}"""))
        // what can be used comes before what needs a membership
        assertEquals(listOf("YouTube", "Members"), groups.map { it.name })
        assertEquals("https://yt3.ggpht.com/:yt:=w96-h96-c-k-nd", groups[0].emojis[0].picture)
        assertEquals(true, groups[1].emojis.single().locked)
        assertEquals(0, LiveChat.parseEmojis(null).size)
    }

    @Test fun emojisGoByTheirId() {
        val known = listOf(ChatEmoji("UC/1", ":_a:", ""), ChatEmoji("UC/2", ":_a::", ""), ChatEmoji("UC/3", ":_x:", "", locked = true))
        assertEquals("""[{"text":"hi "},{"emojiId":"UC/1"},{"text":" there 😀"}]""", LiveChat.segments("hi :_a: there 😀", known).toString())
        assertEquals("""[{"emojiId":"UC/2"}]""", LiveChat.segments(":_a::", known).toString())
        assertEquals("""[{"text":"plain :_x:"}]""", LiveChat.segments("plain :_x:", known).toString())
    }
}
