package com.streamtube.app.ui.screens.home

import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.streamtube.app.AppContainer
import com.streamtube.app.R
import com.streamtube.app.data.ContentFilter
import com.streamtube.app.data.Kiosk
import com.streamtube.app.data.PersonalFeed
import com.streamtube.app.data.SearchFilter
import com.streamtube.app.data.account.HomeFeedTab
import com.streamtube.app.data.account.HomePage
import com.streamtube.app.data.model.ContentItem
import com.streamtube.app.data.model.PagedResult
import com.streamtube.app.data.model.VideoItem
import com.streamtube.app.ui.Pager
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import org.schabi.newpipe.extractor.Page

/** One Home tab and where its videos come from. */
sealed interface HomeTab {
    data object ForYou : HomeTab
    /** One of the tabs YouTube gives the account over its feed ("Music", "Recently uploaded", …). */
    data class Own(val name: String) : HomeTab
    data object Recent : HomeTab
    data class Topic(val kiosk: Kiosk, val fallbackQuery: String, val label: Int) : HomeTab
}

class HomeViewModel(private val c: AppContainer) : ViewModel() {
    /** What an install without an account offers. */
    private val general: List<HomeTab> = listOf(
        HomeTab.ForYou, HomeTab.Recent,
        HomeTab.Topic(Kiosk.Gaming, "gaming", R.string.home_gaming),
        HomeTab.Topic(Kiosk.Music, "music", R.string.home_music),
        HomeTab.Topic(Kiosk.Podcasts, "podcast", R.string.home_podcasts),
        HomeTab.Topic(Kiosk.Live, "live now", R.string.home_live),
        HomeTab.Topic(Kiosk.Movies, "official trailer", R.string.home_movies),
    )

    private val _tabs = MutableStateFlow(if (c.account.signedIn) listOf(HomeTab.ForYou) else general)

    /** Signed in, the account's own tabs, in YouTube's order; else the general ones. */
    val tabs: StateFlow<List<HomeTab>> = _tabs.asStateFlow()

    /** What asks for each of the account's tabs. It gets old: a new home feed brings new ones. */
    private var own: List<HomeFeedTab> = emptyList()

    private val pagers = HashMap<HomeTab, Pager<ContentItem>>()

    /** Kept here so each tab keeps its scroll position while others are open. */
    val gridStates = HashMap<HomeTab, LazyGridState>()

    val filter = combine(c.settings.settings, c.library.blocked, c.library.history) { s, blocked, history ->
        ContentFilter(s, blocked.map { it.url }.toSet(), history.map { it.videoId }.toSet())
    }.stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val progress = c.library.progress.stateIn(viewModelScope, SharingStarted.Eagerly, emptyMap())

    private val personal = PersonalFeed(c.db, search = { q -> c.youtube.search(q, SearchFilter.Videos).items })

    /** When "All" was last asked for, and whether it is the account's own feed. */
    private var builtAt = 0L
    private var fromAccount = false

    init {
        // Another account, or none: its Home is another one.
        viewModelScope.launch {
            c.account.account.map { it?.let { a -> a.handle ?: a.name } }.distinctUntilChanged().drop(1).collect {
                own = emptyList()
                _tabs.value = if (c.account.signedIn) listOf(HomeTab.ForYou) else general
                pagers.keys.filter { it != HomeTab.ForYou }.forEach { pagers.remove(it); gridStates.remove(it) }
                pagers[HomeTab.ForYou]?.load(refresh = true)
            }
        }
    }

    fun pager(tab: HomeTab): Pager<ContentItem> = pagers.getOrPut(tab) {
        when (tab) {
            HomeTab.ForYou -> Pager(viewModelScope, first = ::all, more = ::moreOfAll, dedupeKey = { it.key })
            is HomeTab.Own -> Pager(
                viewModelScope,
                first = { ownTab(tab.name) },
                more = { page -> paged(c.account.homeFeed(page.id)) },
                dedupeKey = { it.key },
            )
            HomeTab.Recent -> Pager(viewModelScope, first = { PagedResult(recent(), null) }, more = { PagedResult(emptyList(), null) }, dedupeKey = { it.key })
            is HomeTab.Topic -> {
                var usingSearch = false
                Pager(
                    viewModelScope,
                    first = {
                        val r = runCatching { c.youtube.kiosk(tab.kiosk) }.getOrNull()
                        if (r != null && r.items.isNotEmpty()) r else {
                            usingSearch = true
                            c.youtube.search(tab.fallbackQuery, SearchFilter.Videos)
                        }
                    },
                    more = { page ->
                        if (usingSearch) c.youtube.searchMore(tab.fallbackQuery, SearchFilter.Videos, page)
                        else c.youtube.kioskMore(tab.kiosk, page)
                    },
                    dedupeKey = { it.key },
                )
            }
        }
    }

    private fun paged(p: HomePage?): PagedResult<ContentItem> =
        PagedResult(p?.items.orEmpty(), p?.continuation?.let { Page(ACCOUNT, it) })

    /** The account's own feed as YouTube orders it; without an account, one made from what was watched here. */
    private suspend fun all(): PagedResult<ContentItem> {
        val s = c.settings.current
        builtAt = System.currentTimeMillis()
        fromAccount = false
        if (s.homeFeed == "subscriptions") {
            val feed = c.db.feed().latest(200)
            if (feed.isNotEmpty()) {
                val avatars = c.db.subscriptions().list().associate { it.channelUrl to it.avatar }
                return PagedResult(feed.map { it.toVideo(avatars[it.channelUrl]) }, null)
            }
        }
        if (c.account.signedIn) {
            val page = accountHome()
            if (page != null && page.items.isNotEmpty()) {
                fromAccount = true
                return paged(page)
            }
        }
        _tabs.value = general
        val mine = personal.first()
        if (mine.size >= 8) return PagedResult(mine, morePage())
        // New install or little history: YouTube's popular feeds, interleaved.
        val mix = if (mine.isEmpty()) popularMix() else runCatching { popularMix() }.getOrDefault(emptyList())
        val popular = mix.filter { p -> mine.none { it.key == p.key } }.shuffled()
        personal.addShown(popular)
        return PagedResult(mine + popular, morePage())
    }

    private suspend fun moreOfAll(page: Page): PagedResult<ContentItem> =
        if (page.url == ACCOUNT) paged(c.account.homeFeed(page.id))
        else personal.next().let { PagedResult(it, morePage()) }

    private suspend fun accountHome(): HomePage? {
        val page = try {
            c.account.homeFeed()
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (_: Exception) {
            null
        } ?: return null
        if (page.items.isNotEmpty()) {
            own = page.tabs
            _tabs.value = listOf(HomeTab.ForYou) + page.tabs.map { HomeTab.Own(it.name) }
        }
        return page
    }

    private suspend fun ownTab(name: String): PagedResult<ContentItem> {
        suspend fun ask() = own.find { it.name == name }?.let { c.account.homeFeed(it.token) }
        val first = try {
            ask()
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (_: Exception) {
            null
        }
        if (first != null && first.items.isNotEmpty()) return paged(first)
        accountHome()
        return paged(ask())
    }

    private fun morePage(): Page? = if (personal.hasMore) Page("streamtube:home") else null

    /**
     * Brings "All" up to date on coming back to it, unless the user is reading further down: the
     * account's feed when it is old, the one made here once something new was watched.
     */
    fun refreshIfOld() {
        val pager = pagers[HomeTab.ForYou] ?: return
        val st = pager.state.value
        if (!st.loaded || st.loading || st.refreshing) return
        val g = gridStates[HomeTab.ForYou]
        if (g != null && g.firstVisibleItemIndex > 2) return
        if (fromAccount) {
            if (System.currentTimeMillis() - builtAt > 45 * 60_000L) pager.load(refresh = true)
            return
        }
        viewModelScope.launch {
            val latest = c.db.history().recent(1).firstOrNull()?.videoId
            if (latest != null && latest != personal.builtFrom && c.settings.current.homeFeed != "subscriptions") pager.load(refresh = true)
        }
    }

    private suspend fun popularMix(): List<ContentItem> = coroutineScope {
        val lists = listOf(Kiosk.Gaming, Kiosk.Podcasts, Kiosk.Music, Kiosk.Live).map { k ->
            async { runCatching { c.youtube.kiosk(k).items }.getOrDefault(emptyList()) }
        }.awaitAll().map { it.toMutableList() }
        if (lists.all { it.isEmpty() }) {
            return@coroutineScope c.youtube.search("popular videos", SearchFilter.Videos).items
        }
        val out = mutableListOf<ContentItem>()
        while (lists.any { it.isNotEmpty() }) lists.forEach { l -> if (l.isNotEmpty()) out += l.removeAt(0) }
        out
    }

    private suspend fun recent(): List<ContentItem> {
        val cutoff = System.currentTimeMillis() - 14L * 86_400_000
        val avatars = c.db.subscriptions().list().associate { it.channelUrl to it.avatar }
        val fromFeed = c.db.feed().latest(300).filter { it.uploadedAt >= cutoff }.map { it.toVideo(avatars[it.channelUrl]) }
        val fromHome = pager(HomeTab.ForYou).state.value.items.filterIsInstance<VideoItem>().filter { (it.uploadedAt ?: 0) >= cutoff }
        return (fromFeed + fromHome).distinctBy { it.id }.sortedByDescending { it.uploadedAt ?: 0 }
    }

    private companion object {
        /** Marks a page of the account's feed; the page's id is what asks YouTube for it. */
        const val ACCOUNT = "iruka:account"
    }
}
