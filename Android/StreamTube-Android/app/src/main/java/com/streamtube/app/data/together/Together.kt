package com.streamtube.app.data.together

import android.content.Context
import android.os.SystemClock
import androidx.compose.runtime.Immutable
import androidx.media3.common.C
import androidx.media3.common.Player
import com.streamtube.app.data.model.VideoItem
import com.streamtube.app.data.prefs.SettingsRepository
import com.streamtube.app.i18n.tr
import com.streamtube.app.player.PlayerManager
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import java.security.SecureRandom
import kotlin.concurrent.thread
import kotlin.math.abs

enum class RoomStage {
    Out,
    /** The host's room is being set up. */
    Opening,
    /** A guest waits to be let in. */
    Knocking,
    In,
}

@Immutable
data class TogetherState(
    val stage: RoomStage = RoomStage.Out,
    val code: String = "",
    val room: RoomInfo = RoomInfo(),
    /** At the door of the host's room. */
    val waiting: List<RoomPerson> = emptyList(),
    /** The guest looks for the host, whose line broke. */
    val lost: Boolean = false,
    /** Went to another film than the room's. */
    val away: Boolean = false,
    val me: Long = Together.HOST,
) {
    val hosting: Boolean get() = me == Together.HOST && (stage == RoomStage.Opening || stage == RoomStage.In)
    /** May pause, move and change the film for everybody. */
    val may: Boolean get() = me == Together.HOST || room.everyone
}

sealed interface RoomEvent {
    data class Message(val text: String) : RoomEvent
    data class Knock(val person: RoomPerson) : RoomEvent
    /** The room's film was opened where nothing played before. */
    data object Opened : RoomEvent
}

/**
 * Watching together: everybody's Iruka plays the film itself, and the room only says which one,
 * where it is and whether it runs. One player leads, the one that was last paused, moved or changed
 * by hand; the others keep to it, a little faster or slower where that is enough.
 * The desktop app's `src/together/mod.rs`, for this player.
 */
class Together(
    private val context: Context,
    private val scope: CoroutineScope,
    private val settings: SettingsRepository,
    private val player: () -> PlayerManager,
) {
    private val _state = MutableStateFlow(TogetherState())
    val state: StateFlow<TogetherState> = _state.asStateFlow()

    private val _events = MutableSharedFlow<RoomEvent>(extraBufferCapacity = 16)
    val events: SharedFlow<RoomEvent> = _events

    private var line = 0L
    private var ticking: Job? = null
    /** Guests by their tokens: who was let in once may come back. */
    private val tokens = HashMap<Long, String>()
    private val known = HashSet<String>()
    /** The player's `moves` as this class knows them: more of them were made by hand. */
    private var moves = 0L
    /** Paused for oneself, while the film goes on for the others. */
    private var held = false
    /** When this player last led, reminded or was put right. */
    private var said = NEVER
    private var reminded = NEVER
    private var sought = NEVER
    /** The film opened last to keep up. */
    private var opened = ""
    private var told = false

    // ------------------------------------------------------------- in and out

    fun open() {
        val code = "%06d".format(java.util.Locale.ROOT, SecureRandom().nextInt(1_000_000))
        if (!begin(TogetherState(RoomStage.Opening, code, RoomInfo(everyone = true, people = listOf(RoomPerson(HOST, myName())))))) return
        listen(RoomLine.host(code))
    }

    fun enter(code: String) {
        // no number yet: the host gives it with the welcome
        if (!begin(TogetherState(RoomStage.Knocking, code, me = NOBODY))) return
        val token = ByteArray(16).also { SecureRandom().nextBytes(it) }.joinToString("") { "%02x".format(it) }
        listen(RoomLine.join(code, myName(), token))
    }

    fun leave() {
        ticking?.cancel()
        ticking = null
        // closing the line closes the room or leaves it
        if (line != 0L) RoomLine.close(line)
        line = 0
        if (_state.value.stage != RoomStage.Out) player().run { led = false; nudge(1f) }
        _state.value = TogetherState()
    }

    private fun begin(at: TogetherState): Boolean {
        val s = settings.current
        if (s.proxyType != "none" && s.proxyHost.isNotBlank()) {
            message(tr("Watching together does not work through a proxy yet"))
            return false
        }
        if (!RoomLine.ready(context)) {
            message(tr("This phone cannot watch together"))
            return false
        }
        leave()
        tokens.clear()
        known.clear()
        moves = player().moves
        held = false; told = false; opened = ""
        said = NEVER; reminded = NEVER; sought = NEVER
        _state.value = at
        return true
    }

    private fun listen(id: Long) {
        line = id
        thread(name = "room", isDaemon = true) {
            while (true) {
                val news = RoomLine.next(id) ?: break
                val heard = roomNews(news) ?: continue
                scope.launch { if (line == id) hear(heard) }
            }
        }
        ticking = scope.launch {
            while (true) {
                delay(TICK)
                tick()
            }
        }
    }

    private fun hear(news: RoomNews) {
        val now = _state.value
        when (news) {
            RoomNews.Open -> _state.update { it.copy(stage = RoomStage.In) }
            is RoomNews.Knock -> {
                val who = RoomPerson(news.id, named(news.name))
                val token = short(news.token, 64)
                _state.update { it.copy(waiting = it.waiting + who) }
                tokens[news.id] = token
                if (token in known) admit(news.id) else _events.tryEmit(RoomEvent.Knock(who))
            }
            is RoomNews.Welcome -> _state.update { it.copy(me = news.you, stage = RoomStage.In, lost = false) }
            is RoomNews.Room -> if (now.me != HOST) {
                // what this player just did is still on its way to the host
                val early = since(said) < 1500
                val mine = now.room.leader == now.me && (news.room.leader == now.me || early)
                val people = news.room.people.take(32).map { it.copy(name = named(it.name)) }
                val room = if (mine) news.room.copy(state = now.room.state, leader = now.room.leader, people = people)
                else news.room.copy(state = news.room.state.checked() ?: RoomFilm(), people = people)
                _state.update { it.copy(room = room, lost = false) }
                tick()
            }
            is RoomNews.Move -> if (now.me == HOST && now.room.people.any { it.id == news.from }) {
                val clock = RoomLine.now(line)
                val film = news.film.checked()
                // said just now, whatever their clock is
                if (film != null && now.room.everyone) setRoom { it.copy(state = film.copy(said = film.said.coerceIn(clock - 3000, clock)), leader = news.from) }
                // also where it was not allowed: that puts them right again
                tell()
                tick()
            }
            is RoomNews.Left -> {
                tokens.remove(news.id)
                val gone = now.room.people.firstOrNull { it.id == news.id }
                _state.update { it.copy(waiting = it.waiting.filter { w -> w.id != news.id }) }
                if (gone != null) {
                    setRoom { r -> r.copy(people = r.people - gone, leader = if (r.leader == news.id) HOST else r.leader) }
                    tell()
                    message(tr("{0} left the room", gone.name))
                }
            }
            RoomNews.Lost -> _state.update { it.copy(lost = true) }
            is RoomNews.Over -> {
                val hosted = now.me == HOST
                leave()
                when (news.end) {
                    "NoRoom" -> message(tr("There is no room with this code"))
                    "Refused" -> message(tr("The host did not let you in"))
                    "Closed" -> if (!hosted) message(tr("The room was closed"))
                    else -> message(tr("Could not reach the network"))
                }
            }
        }
    }

    fun admit(id: Long) {
        val guest = _state.value.waiting.firstOrNull { it.id == id } ?: return
        tokens[id]?.let { known += it }
        say(admitOrder(id))
        _state.update { it.copy(waiting = it.waiting - guest) }
        setRoom { it.copy(people = it.people + guest) }
        tell()
    }

    /** At the door, or out of the room. */
    fun refuse(id: Long) {
        if (id == HOST || !_state.value.hosting) return
        tokens.remove(id)?.let { known -= it }
        _state.update { it.copy(waiting = it.waiting.filter { w -> w.id != id }) }
        setRoom { r -> r.copy(people = r.people.filter { it.id != id }, leader = if (r.leader == id) HOST else r.leader) }
        say(refuseOrder(id))
        tell()
    }

    fun setEveryone(on: Boolean) {
        setRoom { it.copy(everyone = on, leader = if (on) it.leader else HOST) }
        tell()
    }

    /** Back to the film of the room. */
    fun comeBack() {
        held = false
        opened = ""
        _state.update { it.copy(away = false) }
        tick()
    }

    // ------------------------------------------------------- keeping together

    private fun tick() {
        val s = _state.value
        if (s.stage != RoomStage.In || line == 0L) return
        val manager = player()
        val p = manager.player
        val st = manager.state.value
        val now = RoomLine.now(line)
        val video = st.current?.id
        val live = st.details?.isLive ?: st.current?.isLive ?: false
        val paused = !p.playWhenReady
        val time = p.currentPosition / 1000.0
        val duration = p.duration.takeIf { it != C.TIME_UNSET && it > 0 }?.div(1000.0) ?: 0.0
        val loading = st.loading || p.playbackState == Player.STATE_IDLE
        // buffering, or silenced for a moment by the phone
        val heldUp = st.buffering || p.playbackSuppressionReason != Player.PLAYBACK_SUPPRESSION_REASON_NONE
        val failed = st.error != null
        val moved = manager.moves != moves
        moves = manager.moves
        val film = s.room.state
        if (s.me == HOST && since(reminded) > REMIND) tell()

        // Paused by a call or for sleep: only for oneself, and going on later moves nobody.
        val back = held && moved && !paused && video == film.video
        if (back) held = false
        // by hand: from now on the others keep to this player
        if (moved && !back && s.may && video != null) {
            held = false
            setRoom { it.copy(leader = s.me) }
            setAway(false)
        }
        val leads = _state.value.room.leader == s.me
        manager.led = !leads && !_state.value.away
        if (leads) {
            if (video == null) return
            val at = if (live) (duration - time).coerceAtLeast(0.0) else time
            val mine = RoomFilm(video, st.current.title, live, at, now, !(paused || loading || heldUp || st.ended || failed), st.speed.toDouble())
            val off = abs(mine.at - film.at(now)) > if (live) 4.0 else 0.6
            if (moved || off || mine.video != film.video || mine.playing != film.playing || mine.speed != film.speed) {
                setRoom { it.copy(state = mine) }
                said = SystemClock.elapsedRealtime()
                if (s.me == HOST) tell() else say(moveOrder(mine))
            }
            manager.nudge(1f)
            return
        }

        if (film.video.isEmpty()) return
        val same = video == film.video
        if (moved && !back) {
            if (!same) setAway(true)
            else {
                held = paused
                if (!paused && !told) {
                    told = true
                    message(tr("Only the host moves the film in this room"))
                }
            }
        }
        if (same && manager.rests) held = true
        if (_state.value.away && same) setAway(false)
        if (!same && !_state.value.away) {
            // closed after it was opened for the room
            if (opened == film.video && video == null) setAway(true)
            else {
                val again = opened == film.video && since(sought) < 8_000
                if (!again) {
                    opened = film.video
                    sought = SystemClock.elapsedRealtime()
                    show(film, now)
                }
                return
            }
        }
        if (_state.value.away || held || loading || failed) {
            manager.nudge(1f)
            return
        }
        opened = film.video
        val want = film.at(now)
        fun rested(wait: Long) = since(sought) > wait
        var seek: Double? = null
        var pace: Double? = 1.0
        if (film.live || live) {
            // the newest picture is not the same second everywhere, so only roughly
            if (film.live && live && duration > 0 && !heldUp && abs((duration - time) - want) > 5 && rested(10_000)) seek = duration - want
        } else if (!film.playing) {
            if (abs(time - want) > 0.3 && !heldUp) seek = want
        } else if (duration <= 0 || want < duration - 0.5) {
            if (heldUp) pace = null
            else when (val step = step(time - want)) {
                Step.Keep -> pace = null
                is Step.Pace -> pace = step.by
                // a little further, for the time it takes
                Step.Jump -> if (rested(4_000)) seek = want + 0.3
            }
        }
        if (seek != null && film.playing) sought = SystemClock.elapsedRealtime()
        val over = st.ended && seek == null
        manager.quietly {
            if (abs(st.speed - film.speed) > 0.001) manager.setRoomSpeed(film.speed.toFloat())
            seek?.let { manager.seekTo((it * 1000).toLong()) }
            if (paused == film.playing && !over) p.playWhenReady = film.playing
            pace?.let { manager.nudge(it.toFloat()) }
        }
    }

    /** Opens the film of the room. */
    private fun show(film: RoomFilm, now: Long) {
        val manager = player()
        val fresh = manager.state.value.current == null
        manager.quietly {
            // from the very start too, not from where it was left last time
            manager.play(VideoItem(film.video, film.title), startMs = if (film.live) null else (film.at(now) * 1000).toLong().coerceAtLeast(1))
        }
        if (fresh) _events.tryEmit(RoomEvent.Opened)
    }

    // ----------------------------------------------------------------- small

    private fun setRoom(change: (RoomInfo) -> RoomInfo) = _state.update { it.copy(room = change(it.room)) }
    private fun setAway(away: Boolean) = _state.update { if (it.away == away) it else it.copy(away = away) }
    private fun say(order: String) { if (line != 0L) RoomLine.say(line, order) }

    private fun tell() {
        reminded = SystemClock.elapsedRealtime()
        say(roomOrder(_state.value.room))
    }

    private fun message(text: String) { _events.tryEmit(RoomEvent.Message(text)) }
    private fun myName() = named(settings.current.roomName)
    private fun named(name: String) = short(name, 32).ifEmpty { tr("Guest") }
    private fun since(moment: Long): Long = if (moment == NEVER) Long.MAX_VALUE else SystemClock.elapsedRealtime() - moment

    companion object {
        /** The host is number 0 in its room. */
        const val HOST = 0L
        private const val NOBODY = -1L
        private const val NEVER = -1L
        private const val TICK = 400L
        /** The host says how things are this often, also when nothing happened. */
        private const val REMIND = 4_000L
    }
}
