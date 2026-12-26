package com.streamtube.app.data

import com.streamtube.app.data.innertube.SearchFilters
import com.streamtube.app.data.innertube.YouTubeWeb
import com.streamtube.app.data.model.VideoItem
import com.streamtube.app.data.prefs.K
import com.streamtube.app.data.prefs.SettingsRepository
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlin.math.ln

/**
 * What a blocked keyword stands for: the words and names that go with it, found on YouTube without
 * an account. The desktop app does the same in src/topics.rs, which says how and why.
 */
@Serializable
data class Topic(
    val words: List<String> = emptyList(),
    /** Channels that had nothing but this among the videos found. */
    val channels: Set<String> = emptySet(),
    /** The videos YouTube itself gives for the keyword. */
    val videos: Set<String> = emptySet(),
    /** Words the user took out; looking the keyword up again doesn't bring them back. */
    val dropped: Set<String> = emptySet(),
    val at: Long = 0,
)

class Topics(
    private val settings: SettingsRepository,
    private val youtube: YouTubeRepository,
    private val commonFile: () -> String,
    private val unmetered: () -> Boolean,
) {
    private val _learning = MutableStateFlow<String?>(null)
    /** The keyword being looked up right now. */
    val learning: StateFlow<String?> = _learning
    private val one = Mutex()

    /** "That word has nothing to do with it." */
    suspend fun drop(keyword: String, word: String) = change { all ->
        val t = all[key(keyword)] ?: return@change all
        // the channels were gathered with that word's help
        all + (key(keyword) to t.copy(words = t.words - word, dropped = t.dropped + word, channels = emptySet()))
    }

    private suspend fun change(f: (Map<String, Topic>) -> Map<String, Topic>) =
        settings.edit { it[K.keywordTopics] = Json.encodeToString(f(parse(it[K.keywordTopics].orEmpty()))) }

    /** Looks up the keywords that haven't been yet, and forgets those no longer blocked. */
    suspend fun catchUp() = one.withLock {
        val tried = HashSet<String>()
        while (true) {
            val s = settings.settings.first()
            if (!s.blockTopics) return@withLock
            val wanted = s.blockedKeywords.map(::key).filter { it.isNotEmpty() }
            val known = parse(s.keywordTopics)
            if (known.keys.any { it !in wanted }) change { all -> all.filterKeys { it in wanted } }
            val old = System.currentTimeMillis() / 1000 - KEEP_DAYS * 86400
            // a new keyword right away; looking an old one up again can wait for Wi-Fi
            val k = wanted.firstOrNull { it !in tried && (known[it] == null || known.getValue(it).at < old && unmetered()) } ?: return@withLock
            tried += k
            _learning.value = k
            try {
                val t = withContext(Dispatchers.Default) { learn(k) }
                change { all ->
                    val dropped = all[k]?.dropped.orEmpty()
                    all + (k to t.copy(words = t.words - dropped, dropped = dropped))
                }
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                // offline or refused: tried again at the next start
            } finally {
                _learning.value = null
            }
        }
    }

    private suspend fun learn(k: String): Topic = coroutineScope {
        val common = Common.of(commonFile)
        val gate = Semaphore(AT_ONCE)
        val first = YouTubeWeb.search(k, SearchFilters())
        val more = first.continuation?.let { t -> attempt { YouTubeWeb.searchMore(t).items } }.orEmpty()
        val base = videos(first.items + more)
        val completions = ('a'..'z').map { a -> async { gate.withPermit { attempt { youtube.suggestions("$k $a") }.orEmpty() } } }.awaitAll()
        val tried = toTry(k, base, completions, common)
        val results = tried.map { g ->
            async {
                gate.withPermit {
                    attempt { Found(g, videos(YouTubeWeb.search(g, SearchFilters()).items), videos(YouTubeWeb.search("$g $k", SearchFilters()).items)) }
                }
            }
        }.awaitAll()
        if (tried.isNotEmpty() && results.all { it == null }) error("no answer from YouTube")
        conclude(k, base, results.filterNotNull(), common)
    }

    private suspend fun <T> attempt(f: suspend () -> T): T? = try {
        f()
    } catch (e: CancellationException) {
        throw e
    } catch (_: Exception) {
        null
    }

    /** A word tried: what it finds [alone] and [with] the keyword. */
    class Found(val word: String, val alone: List<VideoItem>, val with: List<VideoItem>)

    /** How often words turn up in titles of all kinds: a word common there says nothing about a topic. */
    class Common(text: String) {
        val of: Double
        private val counts = HashMap<String, Int>()

        init {
            val lines = text.lineSequence().iterator()
            of = lines.next().toDouble()
            lines.forEach { l -> val t = l.indexOf('\t'); if (t > 0) counts[l.substring(0, t)] = l.substring(t + 1).toInt() }
        }

        fun times(g: String) = counts[g] ?: 0

        /** The same, give or take a plural. */
        fun commonness(g: String) = maxOf(times(g), times(g + "s"), if (g.endsWith("s")) times(g.dropLast(1)) else 0)

        companion object {
            fun of(file: () -> String) = Common(file())
        }
    }

    /** A video's title and channel, ready for many words to be looked for in it. */
    class Seen(private val v: VideoItem) {
        private val title = v.title.lowercase()
        private val channel = v.channelName.lowercase()
        private val flat = flat("${v.title} | ${v.channelName}")

        /** The keyword itself. A very short one ("ai") only counts as a word of its own, not inside "said". */
        fun says(k: String) = if (k.length <= 3 && !unspaced(k)) has(key(k)) else title.contains(k) || channel.contains(k)

        fun has(word: String) = word.isNotEmpty() && (if (unspaced(word)) flat.contains(word) else holds(flat, word))

        fun isAbout(k: String, t: Topic) =
            v.id in t.videos || has(key(k)) || t.words.any(::has) || (v.channelUrl.isNotEmpty() && v.channelUrl in t.channels)
    }

    companion object {
        /** Names change (new characters, new groups), so a keyword is looked up again after this. */
        private const val KEEP_DAYS = 30L
        /** Words tried per keyword; each takes two searches. */
        private const val TRIED = 44
        private const val AT_ONCE = 4
        private val json = Json { ignoreUnknownKeys = true }

        @Volatile private var parsed: Pair<String, Map<String, Topic>> = "" to emptyMap()

        /** The learned topics as the settings keep them; the last answer is reused, as lists ask for it over and over. */
        fun parse(text: String): Map<String, Topic> {
            val p = parsed
            if (p.first == text) return p.second
            val m = if (text.isEmpty()) emptyMap() else runCatching { json.decodeFromString<Map<String, Topic>>(text) }.getOrDefault(emptyMap())
            parsed = text to m
            return m
        }

        fun key(keyword: String) = words(keyword).joinToString(" ")

        fun words(s: String): List<String> =
            s.lowercase().replace('’', '\'').split(WORD_ENDS).map { it.trim('\'') }.filter { it.isNotEmpty() }

        private val WORD_ENDS = Regex("[^\\p{L}\\p{N}\\p{M}']+")

        private fun flat(s: String) = words(s).joinToString(" ", " ", " ")

        /** [word] as a whole word (or its plural) in a [flat] text. */
        fun holds(flat: String, word: String) = flat.contains(" $word ") || flat.contains(" ${word}s ")

        /** Written without spaces between the words: Japanese, Chinese, Korean endings. */
        fun unspaced(s: String) = s.any { it in '\u3040'..'\u30ff' || it in '\u4e00'..'\u9fff' || it in '\uac00'..'\ud7af' }

        private fun videos(items: List<com.streamtube.app.data.model.ContentItem>) = items.filterIsInstance<VideoItem>().filter { !it.isShort }

        private val FILLER = ("the a an and or of to in on for with is are was were be my your you i we it this that how why what from at by vs ft feat " +
            "official video full new hd 4k part ep tập phần của là và cho với một những các có không khi này đã được trong người về ra đi lại như").split(" ").toSet()
        private val PIECE_ENDS = "|:-–—!?.,()[]/\"“”•#【】「」".toCharArray()

        /** Every run of one to three words that stands on its own in a title. */
        fun phrases(title: String): Set<String> {
            val out = HashSet<String>()
            for (piece in title.split(*PIECE_ENDS)) {
                val w = words(piece)
                for (n in 1..3) for (g in w.windowed(n)) {
                    if (g.first() in FILLER || g.last() in FILLER) continue
                    if (n == 1 && g[0].length < 3 && ascii(g[0])) continue
                    if (g.all { x -> x.all { it in '0'..'9' } }) continue
                    out += g.joinToString(" ")
                }
            }
            return out
        }

        private fun ascii(s: String) = s.all { it.code < 128 }

        private fun channel(v: VideoItem) = v.channelUrl.ifEmpty { v.channelName }

        /** Whether [g] holds the keyword, or is only a piece of it. */
        private fun partOf(k: String, g: String) = holds(" $g ", k) || k.split(" ").toSet().containsAll(g.split(" "))

        /** Words that titles from several channels share here, but titles in general don't; best first. */
        private fun shared(videos: List<VideoItem>, k: String, common: Common): List<String> {
            val by = HashMap<String, HashSet<String>>()
            for (v in videos) for (g in phrases(v.title)) by.getOrPut(g) { HashSet() } += channel(v)
            val channels = videos.map(::channel).toSet().size.coerceAtLeast(1).toDouble()
            val found = by.filter { (g, c) -> c.size >= 2 && !partOf(k, g) }.mapNotNull { (g, c) ->
                val lift = (c.size / channels) / ((common.times(g) + 0.5) / common.of)
                if (lift >= 8) Triple(c.size * ln(lift), c.size, g) else null
            }.sortedWith(compareByDescending<Triple<Double, Int, String>> { it.first }.thenBy { it.third })
            return found.filter { (_, n, g) -> found.none { (_, m, h) -> h != g && m == n && holds(" $h ", g) } }.map { it.third }
        }

        /** What to try: shared words, then the names YouTube completes the keyword with. */
        fun toTry(k: String, base: List<VideoItem>, completions: List<List<String>>, common: Common): List<String> {
            val score = HashMap<String, Int>()
            shared(base, k, common).take(24).forEachIndexed { n, g -> score.merge(g, 30 - n, Int::plus) }
            val met = HashSet<String>()
            val per = HashMap<Char, Int>()
            for (list in completions) for (c in list.take(10)) {
                val s = flat(c)
                if (!holds(s, k)) continue
                val g = s.replaceFirst(" $k ", " ").trim()
                if (g.isEmpty()) continue
                val n = per[g[0]] ?: 0
                if (n >= 3 || g.split(" ").size > 2 || common.commonness(g) > 12 || !met.add(g)) continue
                per[g[0]] = n + 1
                score.merge(g, 13 - 3 * n + if (common.times(g) == 0 && ' ' !in g) 6 else 0, Int::plus)
            }
            val out = ArrayList<String>()
            for ((g, _) in score.entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key }).map { it.key to it.value }) {
                if (common.commonness(g) > 12 || g.length < 3 && ascii(g) || g.all { it in '0'..'9' || it == ' ' } || partOf(k, g)) continue
                if (out.count { h -> holds(" $h ", g) || holds(" $g ", h) } < 2) out += g
                if (out.size == TRIED) break
            }
            return out
        }

        /**
         * Whether a word belongs: [says] is the share of its videos with the keyword on them, [same] how
         * many of twenty stay when the keyword is added to the search.
         */
        fun belongs(commonness: Int, says: Float, same: Int) =
            // met now and then in any titles: the match has to be a strong one
            if (commonness > 4) same >= 8 || (says >= 0.7f && same >= 6)
            else says >= 0.6f || (says >= 0.3f && same >= 3) || same >= (if (commonness == 0) 4 else 6)

        private fun mentions(v: VideoItem, k: String): Boolean {
            val f = flat("${v.title} | ${v.channelName} | ${v.snippet.orEmpty()}")
            return if (unspaced(k)) f.contains(k) else holds(f, k)
        }

        fun conclude(k: String, base: List<VideoItem>, results: List<Found>, common: Common): Topic {
            val all = results.filter { r ->
                val alone = r.alone.take(20)
                if (alone.size < 8) return@filter false
                val with = r.with.take(20).map { it.id }.toSet()
                belongs(common.commonness(r.word), alone.count { mentions(it, k) } / alone.size.toFloat(), alone.map { it.id }.toSet().count { it in with })
            }.map { it.word }
            val good = all.filter { g -> all.none { h -> h != g && holds(" $g ", h) } }
            // channels with several videos here and every one of them about it; a short keyword is a
            // vague one: a news channel says "ai" three times in a row easily
            val enough = if (k.length > 3) 3 else 5
            val channels = (base + results.flatMap { it.alone }).distinctBy { it.id }.filter { it.channelUrl.isNotEmpty() }.groupBy { it.channelUrl }
                .filter { (_, vs) -> vs.size >= enough && vs.all { v -> Seen(v).let { s -> s.has(k) || good.any(s::has) } } }.keys
            return Topic(good, channels.toSortedSet(), base.map { it.id }.toSet(), at = System.currentTimeMillis() / 1000)
        }
    }
}
