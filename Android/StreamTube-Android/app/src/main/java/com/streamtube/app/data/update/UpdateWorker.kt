package com.streamtube.app.data.update

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import com.streamtube.app.MainActivity
import com.streamtube.app.R
import com.streamtube.app.StreamTubeApp
import com.streamtube.app.i18n.tr
import java.util.concurrent.TimeUnit

/** Looks for a new version once a day while the app is closed, and tells about each one once. */
class UpdateWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val updater = (applicationContext as? StreamTubeApp)?.container?.updater ?: return Result.success()
        updater.lookWhileClosed()?.let { UpdateNotice.show(applicationContext, it.version) }
        return Result.success()
    }

    companion object {
        private const val NAME = "updates"

        /** Starts or stops the daily look, as the setting says. */
        fun follow(context: Context, wanted: Boolean) {
            val work = WorkManager.getInstance(context)
            if (!wanted) { work.cancelUniqueWork(NAME); return }
            val daily = PeriodicWorkRequestBuilder<UpdateWorker>(1, TimeUnit.DAYS)
                .setInitialDelay(12, TimeUnit.HOURS)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).setRequiresBatteryNotLow(true).build())
                .build()
            work.enqueueUniquePeriodicWork(NAME, ExistingPeriodicWorkPolicy.KEEP, daily)
        }
    }
}

/** The notification that a version is out. */
object UpdateNotice {
    private const val CHANNEL = "updates"
    // Clear of the player's (1001) and the downloads' (from 100000).
    private const val ID = 2001

    fun show(context: Context, version: String) {
        val notifications = context.getSystemService(NotificationManager::class.java)
        notifications.createNotificationChannel(
            NotificationChannel(CHANNEL, tr("Updates"), NotificationManager.IMPORTANCE_DEFAULT).apply { description = tr("Tells you when a new version of Iruka is out") },
        )
        val open = PendingIntent.getActivity(
            context, 2,
            Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP).putExtra(MainActivity.EXTRA_OPEN_UPDATE, true),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val notice = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(tr("Iruka {0} is out", version))
            .setContentText(tr("Tap to see what's new and update"))
            .setAutoCancel(true)
            .setContentIntent(open)
            .build()
        // Without the permission Android drops it silently; some makers throw instead.
        runCatching { notifications.notify(ID, notice) }
    }

    fun clear(context: Context) {
        runCatching { context.getSystemService(NotificationManager::class.java).cancel(ID) }
    }
}
