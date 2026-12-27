package com.streamtube.app.data

import android.content.Context
import com.streamtube.app.data.account.AccountRepository
import com.streamtube.app.data.db.AppDatabase
import com.streamtube.app.data.db.Subscription
import com.streamtube.app.data.innertube.InnerTube
import com.streamtube.app.data.innertube.Items
import com.streamtube.app.data.innertube.J
import com.streamtube.app.data.innertube.J.get
import com.streamtube.app.data.model.VideoItem
import com.streamtube.app.data.prefs.SettingsRepository
import com.streamtube.app.i18n.tr
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.put
import java.io.IOException

/** One notification. */
@Serializable
data class Note(
    val id: String,
    val text: String,
    /** "3 hours ago" as YouTube says it; empty where [at] is known. */
    val said: String = "",
    val at: Long = 0,
    val avatar: String? = null,
    val picture: String? = null,
    val url: String,
    val read: Boolean = false,
    /** Tells YouTube that it was opened. */
    val opened: String? = null,
) {
    val isShort: Boolean get() = "/shorts/" in url

    /** "X uploaded" and the title, for the two lines of a system notification. */
    fun halves(): Pair<String, String> {
        val at = text.indexOf(": ")
        return if (at > 0 && text.substring(at + 2).isNotBlank()) text.substring(0, at) to text.substring(at + 2) else "Iruka" to text
    }
}

data class BellState(
    val notes: List<Note> = emptyList(),
    /** New since the list was last opened. */
    val unseen: Int = 0,
    val loading: Boolean = false,
    val failed: Boolean = false,
)

/** What one channel may tell about. */
enum class BellLevel {
    All,
    /** What YouTube thinks matters; without an account, only live streams. */
    Some,
    None,
}

/**
 * What the channels of the user are up to, like the bell on youtube.com (the desktop app's `src/bell.rs`).
 *
 * With a browser sign-in these are the account's own notifications, and the bell of a channel is the
 * one the account has there. Without one, Iruka looks itself after the channels whose bell was turned
 * on here. YouTube counts notifications as seen everywhere once their list is asked for, so only their
 * number is asked for as time goes by, and the list when somebody wants to read it or a new one is to
 * be told about.
 */
class Bell(
    private val context: Context,
    private val scope: CoroutineScope,
    private val account: AccountRepository,
    private val db: AppDatabase,
    private val youtube: YouTubeRepository,
    private val settings: SettingsRepository,
) {
    private val kept = context.getSharedPreferences("bell", Context.MODE_PRIVATE)
    private val lock = Mutex()
    private val _state = MutableStateFlow(BellState(read("notes") ?: emptyList(), kept.getInt("held", 0)))
    val state: StateFlow<BellState> = _state.asStateFlow()

    private val _levels = MutableStateFlow<Map<String, BellLevel>>(read(table()) ?: emptyMap())
    /** The bells that are known of, by channel id. */
    val levels: StateFlow<Map<String, BellLevel>> = _levels.asStateFlow()

    /** One per look, so an older one that is still under way doesn't undo a newer one. */
    private var turn = 0L
    /** Counts the accounts, so what was asked for one isn't kept for the next. */
    @Volatile private var owner = 0

    /** The account's own notifications are there to be read. */
    val ofAccount: Boolean get() = account.webAuth() != null

    /** There is something to look for. */
    fun wanted(): Boolean = settings.current.bell && (ofAccount || _levels.value.any { it.value != BellLevel.None })

    /** Signed in or out: other bells and other news. */
    fun accountChanged() {
        turn++
        owner++
        kept.edit().remove("notes").remove("held").remove("counted").remove("told").apply()
        _state.value = BellState()
        _levels.value = read(table()) ?: emptyMap()
    }

    /** Looks for news; what is to be told about on the phone comes back. */
    suspend fun look(): List<Note> = lock.withLock {
        if (!wanted()) return emptyList()
        try {
            if (ofAccount) lookAtAccount() else lookAtChannels()
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            emptyList()
        }
    }

    private suspend fun lookAtAccount(): List<Note> {
        val mine = turn
        val count = unseenCount()
        if (turn != mine) return emptyList()
        val fresh = news(kept.getInt("counted", -1), count)
        val tell = fresh > 0 && settings.current.bellNotices
        // where their list cannot be had now, the next look tells about them
        kept.edit().putInt("counted", if (tell) count - fresh else count).apply()
        _state.update { it.copy(unseen = held() + count) }
        if (!tell) return emptyList()
        val notes = accountNotes()
        val unknown = learnNotes(notes)
        if (turn == mine) {
            // YouTube starts counting anew once its list was asked for
            val unseen = held() + (unknown?.size?.coerceAtMost(count) ?: count)
            kept.edit().putInt("held", unseen).putInt("counted", 0).apply()
            _state.update { it.copy(unseen = unseen) }
        }
        _state.update { it.copy(notes = notes) }
        keep(notes)
        return unknown.orEmpty().filter { !it.read }.take(fresh).filter { !(settings.current.hideShorts && it.isShort) }
    }

    /**
     * The notes that were in no list before, or null where no list was remembered yet. The number alone
     * doesn't say which are new: YouTube keeps some that matter at the top for days, and counts anew what
     * was there already.
     */
    private fun learnNotes(notes: List<Note>): List<Note>? = synchronized(kept) {
        val known: List<String>? = read("told")
        val (new, told) = unknown(notes, known)
        write("told", told)
        if (known == null) null else new
    }

    private suspend fun lookAtChannels(): List<Note> {
        val levels = _levels.value
        val subs = db.subscriptions().list().filter { (levels[it.channelId] ?: BellLevel.None) != BellLevel.None }.take(CHANNELS)
        if (subs.isEmpty()) return emptyList()
        val known: Map<String, List<String>> = read("known") ?: emptyMap()
        val now = HashMap<String, List<String>>()
        val fresh = ArrayList<Note>()
        for (some in subs.chunked(3)) coroutineScope {
            some.map { sub -> async { sub to lookAt(sub, levels.getValue(sub.channelId), known[sub.channelId]) } }.awaitAll()
        }.forEach { (sub, looked) ->
            // nothing at all on the first look: it failed, and the next one is the first
            if (looked.second.isEmpty() && sub.channelId !in known) return@forEach
            fresh += looked.first
            now[sub.channelId] = looked.second
        }
        write("known", now)
        if (fresh.isEmpty()) return emptyList()
        val notes = (fresh + _state.value.notes).distinctBy { it.id }.take(KEEP)
        val unseen = held() + fresh.size
        _state.update { it.copy(notes = notes, unseen = unseen) }
        kept.edit().putInt("held", unseen).apply()
        keep(notes)
        return if (settings.current.bellNotices) fresh.filter { !(settings.current.hideShorts && it.isShort) } else emptyList()
    }

    /** What is new on a channel, and what to remember of it. */
    private suspend fun lookAt(sub: Subscription, level: BellLevel, known: List<String>?): Pair<List<Note>, List<String>> {
        val streams = quietly {
            Items.collect(InnerTube.call("browse") { put("browseId", sub.channelId); put("params", LIVE_TAB) }["contents"]).items.filterIsInstance<VideoItem>()
        }
        val uploads = if (level == BellLevel.All) quietly { youtube.channelFeed(sub.channelUrl) } else emptyList()
        val (new, seen) = sift(streams, uploads, known)
        val now = System.currentTimeMillis()
        return new.map { (v, live) ->
            Note(
                id = v.id,
                text = if (live) tr("{0} is live: {1}", sub.name, v.title) else tr("{0} uploaded: {1}", sub.name, v.title),
                at = if (live) now else v.uploadedAt ?: now,
                avatar = sub.avatar, picture = "https://i.ytimg.com/vi/${v.id}/mqdefault.jpg",
                url = "https://www.youtube.com/" + (if (v.isShort) "shorts/" else "watch?v=") + v.id,
            )
        } to seen
    }

    private suspend fun <T> quietly(ask: suspend () -> List<T>): List<T> = try { ask() } catch (e: CancellationException) { throw e } catch (_: Exception) { emptyList() }

    /** The list was opened: everything in it is seen, and it is fetched anew. */
    fun opened() {
        val mine = ++turn
        kept.edit().putInt("held", 0).apply()
        _state.update { it.copy(unseen = 0, failed = false, loading = ofAccount) }
        BellNotice.clear(context)
        if (!ofAccount) return
        scope.launch {
            val notes = runCatching { accountNotes() }
            if (turn != mine) return@launch
            if (notes.isSuccess) kept.edit().putInt("counted", 0).apply()
            _state.update { it.copy(notes = notes.getOrDefault(it.notes), loading = false, failed = notes.isFailure) }
            notes.getOrNull()?.let { learnNotes(it); keep(it) }
        }
    }

    /** A notification was followed. */
    fun followed(note: Note) {
        _state.update { s -> s.copy(notes = s.notes.map { if (it.id == note.id) it.copy(read = true) else it }) }
        keep(_state.value.notes)
        val token = note.opened ?: return
        scope.launch { runCatching { InnerTube.call("notification/record_interactions", auth = account.webAuth() ?: return@launch) { put("serializedRecordNotificationInteractionsRequest", token) } } }
    }

    // ------------------------------------------------- the bell of one channel

    /** Null where it isn't known: the account's bells are looked up when they are asked for. */
    fun level(channel: String, levels: Map<String, BellLevel> = _levels.value): BellLevel? = levels[channel] ?: if (ofAccount) null else BellLevel.None

    /** Finds out how the account's bell for a channel stands. */
    suspend fun learn(channel: String) {
        if (!ofAccount || !channel.startsWith("UC")) return
        val (now, _) = runCatching { accountBell(channel) }.getOrNull() ?: return
        remember(channel, now)
    }

    /** Finds out how the account's bells for all of its channels stand. */
    suspend fun learnAll() {
        if (!ofAccount) return
        val mine = owner
        runCatching {
            var token: String? = null
            repeat(PAGES) {
                val page = InnerTube.call("browse", auth = account.webAuth() ?: return) {
                    if (token != null) put("continuation", token) else put("browseId", "FEchannels")
                }
                checkSignedIn(page)
                val found = parseBells(page)
                // signed out, or in as somebody else, in between
                if (owner != mine) return
                _levels.update { it + found }
                token = Items.collect(page).continuation ?: return@runCatching
            }
        }.onFailure { if (it is CancellationException) throw it }
        if (owner == mine) write(table(), _levels.value)
    }

    suspend fun setLevel(channel: String, to: BellLevel) {
        if (ofAccount) {
            val params = accountBell(channel)?.second?.get(to) ?: throw IOException(tr("This channel has no bell"))
            checkSignedIn(InnerTube.call("notification/modify_channel_preference", auth = account.webAuth()) { put("params", params) })
        } else {
            // with other things to look for, what is there already is not news
            write("known", (read<Map<String, List<String>>>("known") ?: emptyMap()) - channel)
        }
        remember(channel, to)
    }

    private fun remember(channel: String, level: BellLevel) {
        _levels.update { it + (channel to level) }
        write(table(), _levels.value)
    }

    private suspend fun accountBell(channel: String): Pair<BellLevel, Map<BellLevel, String>>? =
        parseBell(InnerTube.call("browse", auth = account.webAuth()) { put("browseId", channel) })

    // ------------------------------------------------------------- the account

    private suspend fun unseenCount(): Int {
        val r = InnerTube.call("notification/get_unseen_count", auth = account.webAuth()) {}
        checkSignedIn(r)
        return J.long(J.find(r, "unseenCount"))?.toInt() ?: throw IOException("no count")
    }

    private suspend fun accountNotes(): List<Note> {
        val r = InnerTube.call("notification/get_notification_menu", auth = account.webAuth()) { put("notificationsMenuRequestType", "NOTIFICATIONS_MENU_REQUEST_TYPE_INBOX") }
        checkSignedIn(r)
        return parseNotes(r)
    }

    private fun checkSignedIn(r: JsonObject) {
        if (J.bool(J.at(r, "/responseContext/mainAppWebResponseContext/loggedOut")) == true) throw IOException("signed out")
    }

    private fun held() = kept.getInt("held", 0)
    private fun table() = if (account.webAuth() != null) "bells_account" else "bells"
    private fun keep(notes: List<Note>) = write("notes", notes)
    private inline fun <reified T> read(key: String): T? = kept.getString(key, null)?.let { runCatching { json.decodeFromString<T>(it) }.getOrNull() }
    private inline fun <reified T> write(key: String, value: T) = kept.edit().putString(key, json.encodeToString(value)).apply()

    companion object {
        /** Notifications kept, channels looked at without an account, and videos of each remembered. */
        private const val KEEP = 40
        private const val CHANNELS = 40
        private const val REMEMBER = 60
        /** What is remembered of the account's notifications, so none is told about twice. */
        internal const val TOLD = 400
        /** Pages of the account's channels read at most. */
        private const val PAGES = 40
        /** The "Live" tab of a channel. */
        private const val LIVE_TAB = "EgdzdHJlYW1z8gYECgJ6AA=="
        private val json = Json { ignoreUnknownKeys = true }

        /** Which of [notes] are not [known], and what to know from now on. */
        internal fun unknown(notes: List<Note>, known: List<String>?): Pair<List<Note>, List<String>> {
            // by its number, and by what it says, should the same one come under another number
            fun marks(n: Note) = listOf(n.id, "${n.url} ${n.text}")
            val old = known.orEmpty().toSet()
            return notes.filter { n -> marks(n).none { it in old } } to (notes.flatMap(::marks) + known.orEmpty()).distinct().take(TOLD)
        }

        /** How many came since the last time. The first number says nothing: those may be days old. */
        internal fun news(before: Int, now: Int): Int = when {
            before < 0 -> 0
            // the list was opened somewhere else in between
            now < before -> now
            else -> now - before
        }

        internal fun parseNotes(r: JsonElement): List<Note> = J.findAll(r, "notificationRenderer").mapNotNull { n ->
            val end = n["navigationEndpoint"] ?: return@mapNotNull null
            fun picture(key: String) = J.str(J.arr(n[key]["thumbnails"]).lastOrNull()["url"])
            val url = J.s(end, "/reelWatchEndpoint/videoId")?.let { "/shorts/$it" }
                ?: J.s(end, "/watchEndpoint/videoId")?.let { "/watch?v=$it" }
                ?: J.s(end, "/commandMetadata/webCommandMetadata/url")?.takeIf { it.length > 1 }
                // somebody's comment: the video it is under
                ?: J.str(J.find(end, "videoId"))?.let { "/watch?v=$it" }
                ?: return@mapNotNull null
            Note(
                id = J.str(n["notificationId"]) ?: return@mapNotNull null,
                text = J.optText(n["shortMessage"]) ?: return@mapNotNull null,
                said = J.text(n["sentTimeText"]),
                avatar = picture("thumbnail"), picture = picture("videoThumbnail"),
                url = if (url.startsWith("http")) url else "https://www.youtube.com$url",
                read = J.bool(n["read"]) == true,
                opened = J.s(n, "/recordClickEndpoint/recordNotificationInteractionsEndpoint/serializedInteractionsRequest"),
            )
        }.distinctBy { it.id }

        /** How the bell of a channel stands, and what sets it to each level. */
        internal fun parseBell(page: JsonElement): Pair<BellLevel, Map<BellLevel, String>>? {
            val options = J.find(J.find(page, "subscribeButtonViewModel"), "onShowSubscriptionOptions") ?: return null
            var now: BellLevel? = null
            val set = HashMap<BellLevel, String>()
            for (row in J.findAll(options, "listItemViewModel")) {
                val level = when (J.str(J.find(row, "imageName"))) {
                    "NOTIFICATIONS_ACTIVE" -> BellLevel.All
                    "NOTIFICATIONS_NONE" -> BellLevel.Some
                    "NOTIFICATIONS_OFF" -> BellLevel.None
                    else -> continue
                }
                set[level] = J.str(J.find(row, "modifyChannelNotificationPreferenceEndpoint")["params"]) ?: return null
                if (J.bool(row["isSelected"]) == true) now = level
            }
            return now?.let { it to set }
        }

        /** The bells of the channels on one page of the account's list of them. */
        internal fun parseBells(page: JsonElement): Map<String, BellLevel> = J.findAll(page, "channelRenderer").mapNotNull { c ->
            val bell = J.find(c, "subscriptionNotificationToggleButtonRenderer") ?: return@mapNotNull null
            val now = J.long(bell["currentStateId"]) ?: return@mapNotNull null
            val level = when (J.str(J.find(J.arr(bell["states"]).firstOrNull { J.long(it["stateId"]) == now }, "iconType"))) {
                "NOTIFICATIONS_ACTIVE" -> BellLevel.All
                "NOTIFICATIONS_NONE" -> BellLevel.Some
                "NOTIFICATIONS_OFF" -> BellLevel.None
                else -> return@mapNotNull null
            }
            (J.str(c["channelId"]) ?: return@mapNotNull null) to level
        }.toMap()

        /**
         * The videos nobody was told of yet, and whether each is live, with all to remember now.
         * [streams] are the channel's streams, [uploads] everything it put out.
         */
        internal fun sift(streams: List<VideoItem>, uploads: List<VideoItem>, known: List<String>?): Pair<List<Pair<VideoItem, Boolean>>, List<String>> {
            val ofStreams = streams.mapTo(HashSet()) { it.id }
            val all = streams.filter { it.isLive && !it.isUpcoming }.map { it to true } +
                // a stream is in the uploads from the day it was announced, and is no upload
                uploads.filter { it.id !in ofStreams && !it.isLive && !it.isUpcoming }.map { it to false }
            val ids = all.map { it.first.id }
            // the first look at a channel only learns what is there
            if (known == null) return emptyList<Pair<VideoItem, Boolean>>() to ids.take(REMEMBER)
            // what a look that failed did not see stays known
            return all.filter { it.first.id !in known } to (ids + known.filter { it !in ids }).take(REMEMBER)
        }
    }
}
