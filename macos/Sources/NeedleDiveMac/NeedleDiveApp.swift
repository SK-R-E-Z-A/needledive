import SwiftUI
import AppKit

@main
struct NeedleDiveMacApp: App {
    var body: some Scene {
        WindowGroup("NeedleDive") {
            AssistantView()
                .frame(minWidth: 480, minHeight: 420)
        }
    }
}

@MainActor
struct AssistantView: View {
    @StateObject private var voice = VoiceRecorder()
    @StateObject private var models = VoiceModels()
    @State private var settings = false
    @State private var processing = false
    @State private var confirm = false
    @State private var transcript = ""
    @State private var message = ""

    var body: some View {
        VStack(spacing: 20) {
            HStack {
                if let url = Bundle.module.url(forResource: "logo", withExtension: "png"),
                   let image = NSImage(contentsOf: url) {
                    Image(nsImage: image).resizable().scaledToFit().frame(width: 36, height: 36)
                }
                Text("NeedleDive").font(.title2.bold())
                Spacer()
                Button { settings = true } label: {
                    Image(systemName: "gearshape")
                }
                .accessibilityLabel("Settings")
            }
            Spacer()
            if !transcript.isEmpty { Text(transcript).multilineTextAlignment(.center) }
            Text(processing ? "Interpreting…" : voice.status).multilineTextAlignment(.center)
            Button {
                message = ""
                voice.toggle()
            } label: {
                Image(systemName: "circle.hexagongrid")
                    .font(.system(size: 72))
                    .foregroundStyle(.red)
            }
            .buttonStyle(.plain)
            .disabled(processing)
            .accessibilityLabel(voice.recording ? "Stop recording" : "Start recording")
            if voice.recording {
                Button("Cancel recording") { voice.stop(discard: true) }
            }
            Text(message).foregroundStyle(.secondary).multilineTextAlignment(.center)
            Spacer()
        }
        .padding(24)
        .foregroundStyle(.white)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color.black.ignoresSafeArea())
        .task { await models.checkUpdates() }
        .sheet(isPresented: $settings) { VoiceModelSettings(models: models) }
        .alert("Open settings?", isPresented: $confirm) {
            Button("Open settings") { settings = true }
            Button("Cancel", role: .cancel) {}
        } message: { Text("NeedleDive proposes opening model settings.") }
        .onChange(of: voice.completedURL) { url in
            guard let url else { return }
            process(url)
        }
        .onDisappear { voice.cleanup() }
    }

    private func process(_ url: URL) {
        guard !models.speech.isEmpty, !models.command.isEmpty else {
            message = "Download or choose both models in Settings."
            return
        }
        let speech = models.speech
        let command = models.command
        processing = true
        Task {
            do {
                let proposal = try await Task.detached {
                    try CactusVoice.propose(audio: url, speech: speech, command: command)
                }.value
                transcript = proposal.transcript
                if proposal.action == "open_settings" { confirm = true }
                else { message = "No supported action identified." }
            } catch { message = error.localizedDescription }
            processing = false
        }
    }
}
