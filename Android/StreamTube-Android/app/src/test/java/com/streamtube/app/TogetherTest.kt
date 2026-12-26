package com.streamtube.app

import com.streamtube.app.data.together.RoomFilm
import com.streamtube.app.data.together.RoomInfo
import com.streamtube.app.data.together.RoomNews
import com.streamtube.app.data.together.RoomPerson
import com.streamtube.app.data.together.Step
import com.streamtube.app.data.together.moveOrder
import com.streamtube.app.data.together.roomCode
import com.streamtube.app.data.together.roomJson
import com.streamtube.app.data.together.roomNews
import com.streamtube.app.data.together.roomOrder
import com.streamtube.app.data.together.short
import com.streamtube.app.data.together.spacedCode
import com.streamtube.app.data.together.step
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Watching together: where the film is, and the words phones and computers say to each other. */
class TogetherTest {
    private val film = RoomFilm("aqz-KE-bpKQ", "Big Buck Bunny", at = 10.0, said = 1000, playing = true, speed = 2.0)

    @Test fun theFilmGoesOnBetweenWords() {
        assertEquals(14.0, film.at(3000), 1e-9)
        assertEquals(10.0, film.copy(playing = false).at(3000), 1e-9)
        // behind the newest picture: the same while it plays, more and more while it rests
        assertEquals(10.0, film.copy(live = true).at(3000), 1e-9)
        assertEquals(12.0, film.copy(live = true, playing = false).at(3000), 1e-9)
    }

    @Test fun nonsenseIsNotPlayed() {
        assertNull(film.copy(video = "../../etc").checked())
        assertNull(film.copy(at = Double.NaN).checked())
        assertEquals(5.0, film.copy(speed = 99.0).checked()!!.speed, 0.0)
        assertEquals(200, film.copy(title = "x".repeat(999)).checked()!!.title.length)
    }

    @Test fun smallGapsAreMadeUpAndBigOnesJumped() {
        assertEquals(Step.Jump, step(-3.0))
        assertTrue((step(-0.3) as Step.Pace).by > 1)
        assertTrue((step(0.3) as Step.Pace).by < 1)
        assertEquals(Step.Keep, step(0.08))
        assertEquals(Step.Pace(1.0), step(0.01))
    }

    @Test fun aCodeHasSixDigits() {
        assertEquals("482913", roomCode(" 482 913"))
        assertNull(roomCode("48291"))
        assertEquals("482 913", spacedCode("482913"))
        assertEquals("ab", short("a\u0007b ", 9))
        assertEquals("😀", short("😀😀", 1))
    }

    /** The library speaks serde's JSON: an enum is an object with its name, or only the name. */
    @Test fun wordsOfTheDesktopAreUnderstood() {
        assertEquals(RoomNews.Open, roomNews("""{"Open":null}"""))
        assertEquals(RoomNews.Knock(3, "Mai", "t"), roomNews("""{"Knock":{"id":3,"name":"Mai","token":"t"}}"""))
        val room = RoomInfo(film, 0, true, listOf(RoomPerson(0, "An")))
        val said = roomOrder(room).let { roomJson.parseToJsonElement(it).jsonObject["Say"].toString() }
        assertEquals(RoomNews.Room(room), roomNews("""{"Heard":{"from":0,"word":$said}}"""))
        val move = moveOrder(film).let { roomJson.parseToJsonElement(it).jsonObject["Say"].toString() }
        assertEquals(RoomNews.Move(4, film), roomNews("""{"Heard":{"from":4,"word":$move}}"""))
        assertEquals(RoomNews.Over("NoRoom"), roomNews("""{"Over":"NoRoom"}"""))
        assertNull(roomNews("nothing"))
        assertNotNull(film.checked())
    }
}
