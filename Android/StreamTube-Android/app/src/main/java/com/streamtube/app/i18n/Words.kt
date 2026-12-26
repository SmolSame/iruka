package com.streamtube.app.i18n

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import org.json.JSONObject

/**
 * The words of the interface in the app's language, looked up by their English, as the desktop app
 * does it (its src/i18n/locales). What has no translation stays English.
 */
object Words {
    private var words by mutableStateOf<Map<String, String>>(emptyMap())
    private var language: String? = null

    /** Languages with a file in assets/words. */
    private val KNOWN = setOf("vi", "ru")

    /** Reads the words for the language [context] is shown in, if it isn't the one in use. */
    fun load(context: Context) {
        val now = context.resources.configuration.locales[0].language
        if (now == language) return
        language = now
        words = if (now !in KNOWN) emptyMap() else runCatching {
            val o = JSONObject(context.assets.open("words/$now.json").bufferedReader().use { it.readText() })
            HashMap<String, String>(o.length() * 2).apply { for (k in o.keys()) put(k, o.getString(k)) }
        }.getOrDefault(emptyMap())
    }

    fun of(english: String): String = words[english] ?: english
}

/** [english] in the app's language, with {0}, {1}… standing for [parts]. */
fun tr(english: String, vararg parts: Any?): String {
    var s = Words.of(english)
    parts.forEachIndexed { i, p -> s = s.replace("{$i}", p.toString()) }
    return s
}
