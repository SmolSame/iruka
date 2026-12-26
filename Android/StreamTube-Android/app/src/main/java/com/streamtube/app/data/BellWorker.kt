package com.streamtube.app.data

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.app.NotificationCompat
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import coil3.SingletonImageLoader
import coil3.request.ImageRequest
import coil3.request.allowHardware
import coil3.toBitmap
import com.streamtube.app.MainActivity
import com.streamtube.app.R
import com.streamtube.app.StreamTubeApp
import com.streamtube.app.i18n.tr
import java.util.concurrent.TimeUnit

/** Looks for new videos every half an hour while the app is closed. */
class BellWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val bell = (applicationContext as? StreamTubeApp)?.container?.bell ?: return Result.success()
        BellNotice.show(applicationContext, bell.look())
        return Result.success()
    }

    companion object {
        private const val NAME = "bell"

        /** Starts or stops the looking, as there is something to look for or not. */
        fun follow(context: Context, wanted: Boolean) {
            val work = WorkManager.getInstance(context)
            if (!wanted) { work.cancelUniqueWork(NAME); return }
            val often = PeriodicWorkRequestBuilder<BellWorker>(30, TimeUnit.MINUTES)
                .setInitialDelay(15, TimeUnit.MINUTES)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).setRequiresBatteryNotLow(true).build())
                .build()
            work.enqueueUniquePeriodicWork(NAME, ExistingPeriodicWorkPolicy.KEEP, often)
        }
    }
}

/** New videos as notifications of the phone. */
object BellNotice {
    private const val CHANNEL = "videos"
    // Clear of the player's (1001), the updates' (2001) and the downloads' (from 100000).
    private const val ID = 3001
    /** More at once than this show as one. */
    private const val APART = 3

    suspend fun show(context: Context, notes: List<Note>) {
        if (notes.isEmpty()) return
        val notifications = context.getSystemService(NotificationManager::class.java)
        notifications.createNotificationChannel(
            NotificationChannel(CHANNEL, tr("New videos"), NotificationManager.IMPORTANCE_DEFAULT).apply { description = tr("Videos and streams of the channels whose bell is on") },
        )
        if (notes.size > APART) {
            val list = NotificationCompat.InboxStyle()
            notes.take(6).forEach { list.addLine(it.text) }
            post(notifications, ID, base(context, ID, null).setContentTitle(tr("{0} new notifications", notes.size)).setContentText(notes.first().text).setStyle(list).setNumber(notes.size))
            return
        }
        for (note in notes) {
            val (who, what) = note.halves()
            val id = ID + 1 + (note.id.hashCode() and 0xfff)
            val notice = base(context, id, note).setContentTitle(who).setContentText(what)
            picture(context, note.avatar)?.let { notice.setLargeIcon(it) }
            picture(context, note.picture)?.let { notice.setStyle(NotificationCompat.BigPictureStyle().bigPicture(it).setSummaryText(what)) }
            post(notifications, id, notice)
        }
    }

    private fun base(context: Context, id: Int, note: Note?): NotificationCompat.Builder {
        val open = Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
        if (note != null) open.setAction(Intent.ACTION_VIEW).setData(Uri.parse(note.url)) else open.putExtra(MainActivity.EXTRA_OPEN_BELL, true)
        return NotificationCompat.Builder(context, CHANNEL).setSmallIcon(R.drawable.ic_notification).setAutoCancel(true).setGroup(CHANNEL)
            .setContentIntent(PendingIntent.getActivity(context, id, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
    }

    // Without the permission Android drops it silently; some makers throw instead.
    private fun post(to: NotificationManager, id: Int, notice: NotificationCompat.Builder) { runCatching { to.notify(id, notice.build()) } }

    private suspend fun picture(context: Context, url: String?) = url?.let {
        runCatching { SingletonImageLoader.get(context).execute(ImageRequest.Builder(context).data(it).size(720).allowHardware(false).build()).image?.toBitmap() }.getOrNull()
    }

    /** The list was opened: what it tells needs no telling. */
    fun clear(context: Context) {
        runCatching {
            val notifications = context.getSystemService(NotificationManager::class.java)
            notifications.activeNotifications.filter { it.notification.channelId == CHANNEL }.forEach { notifications.cancel(it.id) }
        }
    }
}
