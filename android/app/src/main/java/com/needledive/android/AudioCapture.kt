package com.needledive.android

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.os.Handler
import android.os.Looper
import java.io.File
import java.io.FileOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

class AudioCapture(private val directory: File) {
    private val main = Handler(Looper.getMainLooper())
    @Volatile private var recording = false
    @Volatile private var canceled = false
    @Volatile private var active = false

    @SuppressLint("MissingPermission")
    fun start(onComplete: (File?, String?) -> Unit): Boolean {
        if (active) return false
        val minimum = AudioRecord.getMinBufferSize(16000, AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT)
        if (minimum <= 0) return false
        val recorder = try {
            AudioRecord(MediaRecorder.AudioSource.MIC, 16000, AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT, maxOf(minimum, 4096))
        } catch (_: Exception) { return false }
        if (recorder.state != AudioRecord.STATE_INITIALIZED) {
            recorder.release()
            return false
        }
        try {
            recorder.startRecording()
        } catch (_: Exception) {
            recorder.release()
            return false
        }
        canceled = false
        active = true
        recording = true
        Thread {
            var file: File? = null
            var error: String? = null
            try {
                directory.mkdirs()
                file = File.createTempFile("voice-", ".wav", directory)
                FileOutputStream(file).use { output ->
                    output.write(ByteArray(44))
                    val buffer = ByteArray(2048)
                    var count = 0
                    while (recording && count < 16000 * 2 * 30) {
                        val n = recorder.read(buffer, 0, minOf(buffer.size, 16000 * 2 * 30 - count))
                        if (n < 0) throw IllegalStateException("Microphone read failed")
                        if (n > 0) {
                            output.write(buffer, 0, n)
                            count += n
                        }
                    }
                    output.channel.position(0)
                    output.write(wavHeader(count))
                }
                if (canceled) { file?.delete(); file = null }
            } catch (e: Exception) {
                file?.delete()
                file = null
                error = e.message ?: "Recording failed"
            } finally {
                try { recorder.stop() } catch (_: Exception) {}
                recorder.release()
                recording = false
                active = false
            }
            val result = file
            val problem = error
            main.post { onComplete(result, problem) }
        }.start()
        return true
    }

    fun stop(discard: Boolean = false) {
        canceled = discard
        recording = false
    }

    private fun wavHeader(bytes: Int): ByteArray {
        val b = ByteBuffer.allocate(44).order(ByteOrder.LITTLE_ENDIAN)
        b.put("RIFF".toByteArray()).putInt(36 + bytes).put("WAVEfmt ".toByteArray())
        b.putInt(16).putShort(1).putShort(1).putInt(16000).putInt(32000)
        b.putShort(2).putShort(16).put("data".toByteArray()).putInt(bytes)
        return b.array()
    }
}
