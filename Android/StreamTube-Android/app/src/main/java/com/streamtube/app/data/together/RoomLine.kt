package com.streamtube.app.data.together

import android.content.Context

/**
 * The line between the people of a room: the desktop app's own, built for phones from `Android/room`.
 * What it hears and is told to say is JSON; `Android/room/src/lib.rs` is its other side.
 */
object RoomLine {
    @Volatile private var ready: Boolean? = null

    /** Loads the library once; false where the app was built without it. */
    @Synchronized
    fun ready(context: Context): Boolean = ready ?: runCatching {
        System.loadLibrary("iruka_room")
        init(context.applicationContext) == 1
    }.getOrDefault(false).also { ready = it }

    private external fun init(app: Context): Int
    external fun host(code: String): Long
    external fun join(code: String, name: String, token: String): Long
    external fun say(id: Long, order: String)
    /** Waits for the next news; null once the line is over. */
    external fun next(id: Long): String?
    /** The host's clock in milliseconds. */
    external fun now(id: Long): Long
    external fun close(id: Long)
}
