package com.streamtube.app

import android.content.Context
import com.streamtube.app.data.FeedRepository
import com.streamtube.app.data.LibraryRepository
import com.streamtube.app.data.YouTubeRepository
import com.streamtube.app.data.db.AppDatabase
import com.streamtube.app.data.net.NetworkOptions
import com.streamtube.app.data.prefs.K
import com.streamtube.app.data.prefs.SettingsRepository
import com.streamtube.app.data.services.DeArrow
import com.streamtube.app.data.services.ReturnYouTubeDislike
import com.streamtube.app.data.services.SponsorBlock
import com.streamtube.app.download.DownloadRepository
import com.streamtube.app.player.PlayerManager
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** What may lie open over any page. */
enum class AppPanel { Bell, Room }

/** Hand-wired dependencies shared by the whole app. */
class AppContainer(val context: Context) {
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    val settings = SettingsRepository(context, scope)
    val db = AppDatabase.build(context)
    val youtube = YouTubeRepository()
    val account = com.streamtube.app.data.account.AccountRepository(secureStore(context))
    val library = LibraryRepository(db, settings)
    val feed = FeedRepository(db, youtube)
    val sponsorBlock = SponsorBlock()
    val dislikes = ReturnYouTubeDislike()
    val topics = com.streamtube.app.data.Topics(
        settings, youtube, commonFile = { context.assets.open("common.tsv").bufferedReader().use { it.readText() } },
        unmetered = { context.getSystemService(android.net.ConnectivityManager::class.java)?.isActiveNetworkMetered == false },
    )
    val deArrow = DeArrow()
    val watchReporter = com.streamtube.app.data.account.WatchReporter(account, settings, scope)
    val player by lazy { PlayerManager(context, scope, youtube, library, settings, sponsorBlock, watchReporter, account::related) }
    val downloads = DownloadRepository(context, db, settings)
    val engagement = com.streamtube.app.data.Engagement(this)
    val accountSync = com.streamtube.app.data.account.AccountSync(account, library)
    val updater = com.streamtube.app.data.update.AppUpdater(context, scope, settings)
    val news = com.streamtube.app.data.update.News(context)
    val bell = com.streamtube.app.data.Bell(context, scope, account, db, youtube, settings)
    val together by lazy { com.streamtube.app.data.together.Together(context, scope, settings) { player } }
    val filmColour by lazy {
        com.streamtube.app.ui.look.FilmColour(context, scope, kotlinx.coroutines.flow.combine(player.state, settings.settings) { p, s -> p.current?.id?.takeIf { s.filmColours } })
    }
    val panel = kotlinx.coroutines.flow.MutableStateFlow<AppPanel?>(null)

    init {
        scope.launch {
            settings.settings.collect { s ->
                NetworkOptions.ipv4Only = s.ipv4Only
                NetworkOptions.proxyType = s.proxyType
                NetworkOptions.proxyHost = s.proxyHost
                NetworkOptions.proxyPort = s.proxyPort
            }
        }
        scope.launch {
            settings.settings.map { it.contentLanguage to it.region }.distinctUntilChanged().collect { (lang, region) ->
                youtube.setLocale(lang, region)
                com.streamtube.app.data.innertube.InnerTube.language = lang.ifBlank { java.util.Locale.getDefault().language }
                com.streamtube.app.data.innertube.InnerTube.region = region.ifBlank { java.util.Locale.getDefault().country.ifBlank { "US" } }
            }
        }
        scope.launch {
            settings.settings.map { listOf(it.preferredCodec, it.forceOriginalAudio, it.captionsByDefault, it.captionLanguage) }
                .distinctUntilChanged().collect { player.applyTrackPreferences() }
        }
        // A new blocked keyword is looked up once, for what goes with it.
        scope.launch {
            settings.settings.map { it.blockTopics to it.blockedKeywords }.distinctUntilChanged().collect { topics.catchUp() }
        }
        // Signing in (either way) brings the account's subscriptions and history in; so does each start.
        scope.launch {
            var wasSignedIn: Boolean? = null
            account.account.map { it != null }.distinctUntilChanged().collect { signedIn ->
                if (signedIn && wasSignedIn != null && wasSignedIn == false) accountSync.sync()
                else if (signedIn && wasSignedIn == null) accountSync.syncIfStale()
                wasSignedIn = signedIn
            }
        }
        // The bell looks around for as long as a page is open; a worker does while none is.
        scope.launch {
            account.web.map { it?.handle ?: it?.name }.distinctUntilChanged().drop(1).collect { bell.accountChanged() }
        }
        scope.launch {
            androidx.lifecycle.ProcessLifecycleOwner.get().lifecycle.repeatOnLifecycle(androidx.lifecycle.Lifecycle.State.STARTED) {
                kotlinx.coroutines.delay(6_000)
                while (true) {
                    com.streamtube.app.data.BellNotice.show(context, bell.look())
                    kotlinx.coroutines.delay(if (bell.ofAccount) 3 * 60_000L else 5 * 60_000L)
                }
            }
        }
        scope.launch {
            kotlinx.coroutines.flow.combine(settings.settings, account.web, bell.levels) { s, _, _ -> s.bell && s.bellNotices && bell.wanted() }
                .distinctUntilChanged().collect { runCatching { com.streamtube.app.data.BellWorker.follow(context, it) } }
        }
        scope.launch {
            if (settings.current.sbUserId.isBlank()) settings.set(K.sbUserId, SponsorBlock.newUserId())
        }
    }
}

/** The Keystore-backed store, or memory where there is no Keystore (unit tests). */
private fun secureStore(context: Context): com.streamtube.app.data.account.SecureStore =
    runCatching { java.security.KeyStore.getInstance("AndroidKeyStore").also { it.load(null) }; com.streamtube.app.data.account.KeystoreSecureStore(context) }
        .getOrElse { com.streamtube.app.data.account.MemorySecureStore() }
