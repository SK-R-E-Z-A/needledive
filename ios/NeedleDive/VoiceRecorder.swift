import AVFoundation
import Combine
import Foundation

@MainActor
final class VoiceRecorder: ObservableObject {
    @Published private(set) var completedURL: URL?
    @Published private(set) var recording = false
    @Published private(set) var status = "Tap the orb to speak"
    private var recorder: AVAudioRecorder?
    private var recordingURL: URL?
    private var limitTask: Task<Void, Never>?
    private var requesting = false

    func toggle() {
        if recording { stop(discard: false); return }
        guard !requesting else { return }
        requesting = true
        Task {
            let allowed = await requestPermission()
            requesting = false
            guard allowed else {
                status = "Microphone permission was denied"
                return
            }
            do {
                try prepareSession()
                if let old = recordingURL { try? FileManager.default.removeItem(at: old) }
                let url = FileManager.default.temporaryDirectory
                    .appendingPathComponent(UUID().uuidString).appendingPathExtension("wav")
                let settings: [String: Any] = [
                    AVFormatIDKey: kAudioFormatLinearPCM,
                    AVSampleRateKey: 16000,
                    AVNumberOfChannelsKey: 1,
                    AVLinearPCMBitDepthKey: 16,
                    AVLinearPCMIsFloatKey: false,
                    AVLinearPCMIsBigEndianKey: false
                ]
                let audio = try AVAudioRecorder(url: url, settings: settings)
                guard audio.record() else { throw RecordingError.startFailed }
                completedURL = nil
                recorder = audio
                recordingURL = url
                recording = true
                status = "Listening · tap to stop"
                limitTask = Task { [weak self] in
                    try? await Task.sleep(nanoseconds: 30_000_000_000)
                    guard !Task.isCancelled else { return }
                    self?.stop(discard: false)
                }
            } catch {
                status = "Could not start recording: \(error.localizedDescription)"
                endSession()
            }
        }
    }

    func stop(discard: Bool) {
        guard recording else { return }
        limitTask?.cancel()
        limitTask = nil
        recorder?.stop()
        recorder = nil
        recording = false
        endSession()
        if discard {
            if let url = recordingURL { try? FileManager.default.removeItem(at: url) }
            recordingURL = nil
            status = "Recording canceled"
        } else {
            status = "Recording ready"
            completedURL = recordingURL
        }
    }

    func cleanup() {
        stop(discard: true)
        if let url = recordingURL { try? FileManager.default.removeItem(at: url) }
        recordingURL = nil
    }

    private enum RecordingError: Error { case startFailed }

    private func requestPermission() async -> Bool {
        await withCheckedContinuation { continuation in
            AVAudioSession.sharedInstance().requestRecordPermission { allowed in
                continuation.resume(returning: allowed)
            }
        }
    }

    private func prepareSession() throws {
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.record, mode: .default)
        try session.setActive(true)
    }

    private func endSession() {
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }
}
