package com.needledive.android

import android.content.Context
import android.net.Uri
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

class ModelStore(private val context: Context) {
    private val prefs = context.getSharedPreferences("voice_models", Context.MODE_PRIVATE)
    private val folder = File(context.filesDir, "models").apply { mkdirs() }

    fun selected(role: String): String? = prefs.getString(role, null)?.let {
        if (File(it).isFile) it else null
    }

    fun import(role: String, uri: Uri) {
        val dest = File.createTempFile(role, ".cact", folder)
        try {
            val input = context.contentResolver.openInputStream(uri) ?: error("Cannot open model")
            input.use { source -> dest.outputStream().use { source.copyTo(it) } }
            require(dest.length() > 0) { "Empty model" }
            prefs.edit().putString(role, dest.absolutePath).remove(role + "_revision").apply()
        } catch (e: Exception) { dest.delete(); throw e }
    }

    private fun revision(repo: String): String {
        val connection = URL("https://huggingface.co/api/models/Cactus-Compute/$repo").openConnection() as HttpURLConnection
        connection.connectTimeout = 15000
        connection.readTimeout = 15000
        return try {
            connection.inputStream.bufferedReader().use { JSONObject(it.readText()).getString("sha") }
        } finally { connection.disconnect() }
    }

    fun updatesAvailable(): List<String> {
        val updates = mutableListOf<String>()
        for (role in listOf("speech", "command")) {
            val current = prefs.getString(role + "_revision", null) ?: continue
            val repo = if (role == "speech") "whistle" else "needle3"
            val latest = try { revision(repo) } catch (_: Exception) { continue }
            if (latest != current) updates.add(repo)
        }
        return updates
    }

    fun download(role: String) {
        val repo = if (role == "speech") "whistle" else "needle3"
        val revision = revision(repo)
        val dest = File.createTempFile(role, ".cact", folder)
        try {
            val url = URL("https://huggingface.co/Cactus-Compute/$repo/resolve/$revision/$repo.cact")
            val download = url.openConnection() as HttpURLConnection
            download.connectTimeout = 15000
            download.readTimeout = 60000
            try { download.inputStream.use { input -> dest.outputStream().use { input.copyTo(it) } } }
            finally { download.disconnect() }
            require(dest.length() > 0) { "Empty download" }
            prefs.edit().putString(role, dest.absolutePath).putString(role + "_revision", revision).apply()
        } catch (e: Exception) { dest.delete(); throw e }
    }
}
