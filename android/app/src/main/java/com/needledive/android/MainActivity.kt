package com.needledive.android

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.widget.ImageView
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import java.io.File

class MainActivity : Activity() {
    private lateinit var capture: AudioCapture
    private lateinit var models: ModelStore
    private lateinit var status: TextView
    private lateinit var transcript: TextView
    private lateinit var orb: Button
    private lateinit var cancel: Button
    private var listening = false
    private var processing = false
    private var alive = true
    private var importRole = "speech"
    private var updateNotice = ""

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        capture = AudioCapture(cacheDir)
        models = ModelStore(this)
        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(24, 24, 24, 24)
            setBackgroundColor(Color.BLACK)
        }
        val logo = ImageView(this).apply {
            setImageResource(R.drawable.needledive_logo)
            contentDescription = "NeedleDive logo"
            layoutParams = LinearLayout.LayoutParams((64 * resources.displayMetrics.density).toInt(), (64 * resources.displayMetrics.density).toInt())
        }
        layout.addView(logo)
        val title = TextView(this).apply {
            text = "NeedleDive"
            textSize = 26f
            setTextColor(Color.WHITE)
        }
        val settings = Button(this).apply {
            text = "Model settings"
            setOnClickListener { settings() }
        }
        transcript = TextView(this).apply { setTextColor(Color.WHITE); gravity = Gravity.CENTER }
        status = TextView(this).apply {
            text = "Tap the orb to speak"
            textSize = 16f
            setTextColor(Color.WHITE)
            gravity = Gravity.CENTER
        }
        orb = Button(this).apply {
            text = "◉"
            textSize = 52f
            setTextColor(Color.RED)
            contentDescription = "Voice control"
            setOnClickListener { toggle() }
        }
        cancel = Button(this).apply {
            text = "Cancel recording"
            visibility = android.view.View.GONE
            setOnClickListener { finishCapture(true) }
        }
        listOf(title, settings, transcript, status, orb, cancel).forEach { layout.addView(it) }
        setContentView(layout)
        Thread {
            val updates = models.updatesAvailable()
            runOnUiThread {
                if (alive && updates.isNotEmpty()) {
                    updateNotice = "Updates available: " + updates.joinToString()
                    if (!listening && !processing) status.text = updateNotice
                }
            }
        }.start()
    }

    private fun toggle() {
        if (processing) return
        if (listening) { finishCapture(false); return }
        if (models.selected("speech") == null || models.selected("command") == null) {
            status.text = "Choose both models in settings first"
            settings()
            return
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 1)
            return
        }
        val started = capture.start { file, error ->
            listening = false
            cancel.visibility = android.view.View.GONE
            if (!alive) { file?.delete(); return@start }
            if (file != null) process(file)
            else {
                orb.isEnabled = true
                status.text = error ?: "Recording canceled"
            }
        }
        if (started) {
            listening = true
            transcript.text = ""
            status.text = "Listening · tap to stop"
            cancel.visibility = android.view.View.VISIBLE
        } else status.text = "Microphone unavailable"
    }

    private fun finishCapture(discard: Boolean) {
        if (!listening) return
        capture.stop(discard)
        listening = false
        orb.isEnabled = false
        status.text = "Finishing recording…"
    }

    private fun process(file: File) {
        val speech = models.selected("speech")
        val command = models.selected("command")
        if (speech == null || command == null) {
            file.delete()
            orb.isEnabled = true
            status.text = "Choose both models in settings"
            return
        }
        processing = true
        orb.isEnabled = false
        status.text = "Transcribing and interpreting…"
        Thread {
            val result = runCatching { CactusBridge.propose(speech, command, file.absolutePath) }
            file.delete()
            runOnUiThread {
                if (!alive) return@runOnUiThread
                processing = false
                orb.isEnabled = true
                result.fold(onSuccess = { proposal ->
                    transcript.text = proposal.transcript
                    status.text = if (proposal.action == null) "No supported action identified" else "Review action"
                    if (proposal.action == "open_settings") {
                        AlertDialog.Builder(this).setTitle("Open model settings?")
                            .setNegativeButton("Cancel", null)
                            .setPositiveButton("Open") { _, _ -> settings() }.show()
                    }
                }, onFailure = { status.text = it.message ?: "Model processing failed" })
            }
        }.start()
    }

    private fun settings() {
        AlertDialog.Builder(this).setTitle(updateNotice.ifEmpty { "Models" })
            .setItems(arrayOf("Speech · Whistle", "Commands · Needle")) { _, index ->
                val role = if (index == 0) "speech" else "command"
                AlertDialog.Builder(this).setTitle("Select $role model")
                    .setItems(arrayOf("Download recommended", "Choose local .cact")) { _, choice ->
                        if (choice == 0) {
                            status.text = "Downloading $role…"
                            Thread {
                                val result = runCatching { models.download(role) }
                                runOnUiThread {
                                    if (alive) status.text = result.fold(
                                        { "$role model downloaded" }, { it.message ?: "Download failed" })
                                }
                            }.start()
                        } else {
                            importRole = role
                            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                                addCategory(Intent.CATEGORY_OPENABLE)
                                type = "*/*"
                            }
                            startActivityForResult(intent, 2)
                        }
                    }.show()
            }.show()
    }

    @Deprecated("Used for local document selection")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        val uri = data?.data
        if (requestCode == 2 && resultCode == RESULT_OK && uri != null) {
            val role = importRole
            status.text = "Importing model…"
            Thread {
                val result = runCatching { models.import(role, uri) }
                runOnUiThread {
                    if (alive) status.text = result.fold(
                        { "$role model selected" }, { it.message ?: "Import failed" })
                }
            }.start()
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == 1 && grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED) toggle()
        else if (requestCode == 1) status.text = "Microphone permission is required"
    }

    override fun onStop() {
        if (listening) finishCapture(true)
        super.onStop()
    }

    override fun onDestroy() {
        alive = false
        capture.stop(true)
        super.onDestroy()
    }
}
