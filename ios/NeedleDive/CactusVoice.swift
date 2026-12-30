import Foundation
#if canImport(cactus)
import cactus
#endif

struct VoiceProposal: Sendable {
    let transcript: String
    let action: String?
}

enum VoiceModelError: LocalizedError {
    case missingModels, runtimeUnavailable, initialization, inference
    var errorDescription: String? {
        switch self {
        case .missingModels: return "Choose both models in Settings first."
        case .runtimeUnavailable: return "The Cactus native framework is not linked in this version."
        case .initialization: return "Could not load the selected model."
        case .inference: return "The model could not complete the request."
        }
    }
}

enum CactusVoice {
    static func propose(audio: URL, speech: String, command: String) throws -> VoiceProposal {
        guard !speech.isEmpty, !command.isEmpty else { throw VoiceModelError.missingModels }
        #if canImport(cactus)
        let transcript = try transcribe(audio: audio, weights: speech)
        guard !transcript.isEmpty else { return VoiceProposal(transcript: "", action: nil) }
        guard let model = cactus_init(command, nil, false) else { throw VoiceModelError.initialization }
        defer { cactus_destroy(model) }
        let messages = try json([["role": "user", "content": transcript]])
        let tools: [[String: Any]] = [
            ["name": "open_settings", "description": "Open this app's settings.",
             "parameters": ["type": "object", "properties": [String: String](), "additionalProperties": false]]
        ]
        var buffer = [CChar](repeating: 0, count: 65536)
        let count = cactus_complete(model, messages, &buffer, buffer.count, nil, try json(tools), nil, nil, nil, 0)
        guard count >= 0 else { throw VoiceModelError.inference }
        let result = try object(String(cString: buffer))
        let calls = result["function_calls"] as? [[String: Any]] ?? []
        let action = calls.count == 1 && calls[0]["name"] as? String == "open_settings" ? "open_settings" : nil
        return VoiceProposal(transcript: transcript, action: action)
        #else
        throw VoiceModelError.runtimeUnavailable
        #endif
    }

    #if canImport(cactus)
    private static func transcribe(audio: URL, weights: String) throws -> String {
        guard let model = cactus_init(weights, nil, false) else { throw VoiceModelError.initialization }
        defer { cactus_destroy(model) }
        var buffer = [CChar](repeating: 0, count: 65536)
        let count = cactus_transcribe(model, audio.path, nil, &buffer, buffer.count, nil, nil, nil, nil, 0)
        guard count >= 0 else { throw VoiceModelError.inference }
        let result = try object(String(cString: buffer))
        return (result["text"] as? String ?? result["response"] as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private static func json(_ value: Any) throws -> String {
        String(decoding: try JSONSerialization.data(withJSONObject: value), as: UTF8.self)
    }

    private static func object(_ value: String) throws -> [String: Any] {
        guard let object = try JSONSerialization.jsonObject(with: Data(value.utf8)) as? [String: Any] else {
            throw VoiceModelError.inference
        }
        return object
    }
    #endif
}
