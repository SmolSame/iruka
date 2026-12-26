package com.streamtube.app.data.together

import com.streamtube.app.data.innertube.J
import com.streamtube.app.data.innertube.J.get
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlin.math.abs

/** What plays, as the leader has it. [said] is the host's time. (The desktop's `src/together/state.rs`.) */
@Serializable
data class RoomFilm(
    val video: String = "",
    val title: String = "",
    val live: Boolean = false,
    /** Seconds into the film; of a live stream, seconds behind its newest picture. */
    val at: Double = 0.0,
    @SerialName("when") val said: Long = 0,
    val playing: Boolean = false,
    val speed: Double = 1.0,
) {
    /** Where the film should be by [now]. */
    fun at(now: Long): Double {
        val gone = (now - said) / 1000.0
        return when {
            !live && playing -> at + gone * speed
            live && !playing -> at + gone
            else -> at
        }
    }

    /** What came over the line, if it can be played. */
    fun checked(): RoomFilm? {
        val id = video.length == 11 && video.all { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' || it == '-' || it == '_' }
        if (!id || !at.isFinite() || !speed.isFinite()) return null
        return copy(at = at.coerceIn(0.0, 1e6), speed = speed.coerceIn(0.1, 5.0), title = short(title, 200))
    }
}

@Serializable
data class RoomPerson(val id: Long, val name: String)

@Serializable
data class RoomInfo(
    val state: RoomFilm = RoomFilm(),
    /** Whose player the others keep to. */
    val leader: Long = 0,
    /** Everybody may pause and move the film, not only the host. */
    val everyone: Boolean = false,
    val people: List<RoomPerson> = emptyList(),
)

/** What happened on the line. */
sealed interface RoomNews {
    data object Open : RoomNews
    data class Knock(val id: Long, val name: String, val token: String) : RoomNews
    data class Welcome(val you: Long) : RoomNews
    data class Room(val room: RoomInfo) : RoomNews
    data class Move(val from: Long, val film: RoomFilm) : RoomNews
    data class Left(val id: Long) : RoomNews
    data object Lost : RoomNews
    /** "NoRoom", "Refused", "Closed" or "Offline" */
    data class Over(val end: String) : RoomNews
}

internal val roomJson = Json { ignoreUnknownKeys = true; encodeDefaults = true }

internal fun roomNews(text: String): RoomNews? = runCatching {
    val (what, with) = (roomJson.parseToJsonElement(text) as JsonObject).entries.first()
    when (what) {
        "Open" -> RoomNews.Open
        "Knock" -> RoomNews.Knock(J.long(with["id"])!!, J.str(with["name"]).orEmpty(), J.str(with["token"]).orEmpty())
        "Heard" -> {
            val (word, inside) = (with["word"] as JsonObject).entries.first()
            when (word) {
                "Welcome" -> RoomNews.Welcome(J.long(inside["you"])!!)
                "Room" -> RoomNews.Room(roomJson.decodeFromJsonElement(inside))
                "Move" -> RoomNews.Move(J.long(with["from"])!!, roomJson.decodeFromJsonElement(inside))
                else -> null
            }
        }
        "Left" -> RoomNews.Left(J.long(with)!!)
        "Lost" -> RoomNews.Lost
        "Over" -> RoomNews.Over(J.str(with).orEmpty())
        else -> null
    }
}.getOrNull()

internal fun admitOrder(id: Long) = """{"Admit":$id}"""
internal fun refuseOrder(id: Long) = """{"Refuse":$id}"""
internal fun roomOrder(room: RoomInfo) = """{"Say":{"Room":${roomJson.encodeToString(room)}}}"""
internal fun moveOrder(film: RoomFilm) = """{"Say":{"Move":${roomJson.encodeToString(film)}}}"""

internal fun short(text: String, most: Int): String {
    val clean = text.filterNot { it.isISOControl() }
    return clean.substring(0, clean.offsetByCodePoints(0, minOf(most, clean.codePointCount(0, clean.length)))).trim()
}

/** Six digits, whatever was typed between them. */
fun roomCode(text: String): String? = text.filter { it in '0'..'9' }.takeIf { it.length == 6 }

/** "482 913", easier to read out. */
fun spacedCode(code: String): String = if (code.length == 6) code.take(3) + " " + code.drop(3) else code

/** What to do about being some seconds ahead of the room. */
internal sealed interface Step {
    data object Keep : Step
    /** Play this much faster or slower for a while. */
    data class Pace(val by: Double) : Step
    data object Jump : Step
}

/** [ahead] is below 0 for a player that is behind. */
internal fun step(ahead: Double): Step = when {
    abs(ahead) > 1.0 -> Step.Jump
    abs(ahead) > 0.12 -> Step.Pace(1 - (ahead * 0.25).coerceIn(-0.1, 0.1))
    abs(ahead) > 0.04 -> Step.Keep
    else -> Step.Pace(1.0)
}
