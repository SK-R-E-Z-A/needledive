import SwiftUI
import Foundation
import UniformTypeIdentifiers

@MainActor
final class VoiceModels: ObservableObject {
    @Published var speech = UserDefaults.standard.string(forKey: "voiceSpeech") ?? ""
    @Published var command = UserDefaults.standard.string(forKey: "voiceCommand") ?? ""
    @Published var status = ""
    @Published var updateMessage = ""
    @Published var downloading = false

    func select(_ source: URL, speechRole: Bool) {
        let access = source.startAccessingSecurityScopedResource()
        defer { if access { source.stopAccessingSecurityScopedResource() } }
        do {
            let destination = try location().appendingPathComponent(UUID().uuidString + ".cact")
            try FileManager.default.copyItem(at: source, to: destination)
            set(destination, speechRole: speechRole)
            status = "Model selected"
        } catch { status = error.localizedDescription }
    }

    func download(speechRole: Bool) async {
        guard !downloading else { return }
        downloading = true
        defer { downloading = false }
        let repo = speechRole ? "whistle" : "needle3"
        status = "Downloading \(repo)…"
        do {
            let revision = try await latestRevision(repo)
            let url = URL(string: "https://huggingface.co/Cactus-Compute/\(repo)/resolve/\(revision)/\(repo).cact")!
            let (temporary, response) = try await URLSession.shared.download(from: url)
            guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
                throw URLError(.badServerResponse)
            }
            let destination = try location().appendingPathComponent(UUID().uuidString + ".cact")
            try FileManager.default.moveItem(at: temporary, to: destination)
            set(destination, speechRole: speechRole, revision: revision)
            status = "Downloaded \(repo)"
        } catch { status = "Download failed: \(error.localizedDescription)" }
    }

    private func location() throws -> URL {
        let dir = try FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask,
            appropriateFor: nil, create: true).appendingPathComponent("NeedleDiveModels", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    func checkUpdates() async {
        var available: [String] = []
        for role in [true, false] {
            let key = role ? "voiceSpeechRevision" : "voiceCommandRevision"
            guard let current = UserDefaults.standard.string(forKey: key) else { continue }
            if let latest = try? await latestRevision(role ? "whistle" : "needle3"), latest != current {
                available.append(role ? "Whistle" : "Needle")
            }
        }
        updateMessage = available.isEmpty ? "" : "Updates available: " + available.joined(separator: ", ")
    }

    private func latestRevision(_ repo: String) async throws -> String {
        let url = URL(string: "https://huggingface.co/api/models/Cactus-Compute/\(repo)")!
        let (data, _) = try await URLSession.shared.data(from: url)
        guard let json = try JSONSerialization.jsonObject(with: data) as? [String: Any],
              let sha = json["sha"] as? String else { throw URLError(.badServerResponse) }
        return sha
    }

    private func set(_ url: URL, speechRole: Bool, revision: String? = nil) {
        if speechRole { speech = url.path } else { command = url.path }
        UserDefaults.standard.set(url.path, forKey: speechRole ? "voiceSpeech" : "voiceCommand")
        let key = speechRole ? "voiceSpeechRevision" : "voiceCommandRevision"
        if let revision { UserDefaults.standard.set(revision, forKey: key) }
        else { UserDefaults.standard.removeObject(forKey: key) }
    }
}

struct VoiceModelSettings: View {
    @ObservedObject var models: VoiceModels
    @State private var importing = false
    @State private var speechRole = true
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Form {
                ForEach([true, false], id: \.self) { role in
                    Section(role ? "Speech · Whistle" : "Commands · Needle") {
                        Text((role ? models.speech : models.command).isEmpty ? "No model selected" : "Model selected")
                        Button("Download recommended") { Task { await models.download(speechRole: role) } }
                            .disabled(models.downloading)
                        Button("Choose local model") { speechRole = role; importing = true }
                    }
                }
                Text(models.status)
            }
            .navigationTitle("Models")
            .toolbar { Button("Done") { dismiss() } }
            .fileImporter(isPresented: $importing, allowedContentTypes: [.data]) { result in
                if case .success(let url) = result { models.select(url, speechRole: speechRole) }
            }
        }
    }
}
