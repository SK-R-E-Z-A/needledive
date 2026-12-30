package com.needledive.android

import org.json.JSONArray
import org.json.JSONObject

object CactusBridge {
    val available: Boolean by lazy {
        try { System.loadLibrary("needledive_cactus"); true }
        catch (_: UnsatisfiedLinkError) { false }
    }

    private external fun transcribeNative(weights: ByteArray, audio: ByteArray): ByteArray
    private external fun completeNative(weights: ByteArray, messages: ByteArray, tools: ByteArray): ByteArray

    data class Proposal(val transcript: String, val action: String?)

    @Synchronized
    fun propose(speech: String, command: String, audio: String): Proposal {
        check(available) { "Cactus native runtime is not linked." }
        val speechResult = transcribeNative(speech.toByteArray(), audio.toByteArray()).decodeToString()
        check(speechResult.isNotEmpty()) { "Could not transcribe audio." }
        val text = JSONObject(speechResult).let { it.optString("text").ifEmpty { it.optString("response") } }.trim()
        if (text.isEmpty()) return Proposal("", null)
        val messages = JSONArray().put(JSONObject().put("role", "user").put("content", text))
        val tools = JSONArray().put(JSONObject().put("name", "open_settings")
            .put("description", "Open this app's settings.")
            .put("parameters", JSONObject().put("type", "object").put("properties", JSONObject())))
        val output = completeNative(command.toByteArray(), messages.toString().toByteArray(),
            tools.toString().toByteArray()).decodeToString()
        check(output.isNotEmpty()) { "Could not interpret the command." }
        val calls = JSONObject(output).optJSONArray("function_calls")
        val action = if (calls?.length() == 1 && calls.optJSONObject(0)?.optString("name") == "open_settings")
            "open_settings" else null
        return Proposal(text, action)
    }
}
