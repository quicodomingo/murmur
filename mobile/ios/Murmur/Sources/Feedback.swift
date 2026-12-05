import SwiftUI
import UIKit

/// «Envia un comentari» (Configuració › Ajuda): the desktop's three kinds, the message and an
/// optional email, to the same Worker (docs/COMENTARIS.md). Only sent on Envia; never anything
/// from the meetings. Without a connection it waits in the outbox and goes the next time the app
/// opens with one.
enum Feedback {
    static let url = URL(string: "https://murmur-feedback.quicodomingo.workers.dev/feedback")!

    enum Outcome { case sent, queued, tooMany, refused }

    /// What goes with the message besides what the person writes: the app, the system, the phone.
    static var system: [String: String] {
        var name = utsname()
        uname(&name)
        let machine = withUnsafeBytes(of: &name.machine) { raw in
            String(decoding: raw.prefix { $0 != 0 }, as: UTF8.self)
        }
        let memory = Int((Double(ProcessInfo.processInfo.physicalMemory) / 1_073_741_824).rounded())
        return [
            "os": "iOS",
            "osVersion": UIDevice.current.systemVersion,
            "machine": machine,
            "memory": "\(memory) GB",
            "language": Bundle.main.preferredLocalizations.first ?? "ca",
        ]
    }

    static var app: String {
        "iphone " + (Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "1.0")
    }

    /// The line under the message: exactly what's added.
    static var details: String {
        let s = system
        return ["Murmur \(app.dropFirst(7))", "iOS \(s["osVersion"] ?? "")", s["machine"] ?? "", s["memory"] ?? "", s["language"] ?? ""].joined(separator: " · ")
    }

    static func body(kind: String, message: String, email: String) -> Data? {
        let email = email.trimmingCharacters(in: .whitespacesAndNewlines)
        let json: [String: Any] = [
            "kind": kind,
            "message": message.trimmingCharacters(in: .whitespacesAndNewlines),
            "email": email.isEmpty ? NSNull() : email,
            "context": NSNull(),
            "app": app,
            "system": system,
        ]
        return try? JSONSerialization.data(withJSONObject: json)
    }

    /// Sends it, or leaves it in the outbox if there's no connection.
    static func send(_ body: Data) async -> Outcome {
        switch await post(body) {
        case .some(200..<300): return .sent
        case .some(429): return .tooMany
        case .some: return .refused
        case nil:
            Outbox.add(body)
            return .queued
        }
    }

    /// The status code, or nil when the Worker couldn't be reached.
    private static func post(_ body: Data) async -> Int? {
        var request = URLRequest(url: url, timeoutInterval: 20)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = body
        guard let (_, response) = try? await URLSession.shared.data(for: request) else { return nil }
        return (response as? HTTPURLResponse)?.statusCode
    }

    /// Messages that couldn't go, one file each (in the app's data folder).
    enum Outbox {
        static var folder: URL {
            FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
                .appendingPathComponent("Murmur/feedback-outbox", isDirectory: true)
        }

        static func add(_ body: Data) {
            try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try? body.write(to: folder.appendingPathComponent("\(UUID().uuidString).json"))
        }

        /// At launch: what's waiting goes now. Kept if still unreachable or too many (429); a
        /// message the Worker refuses is dropped.
        static func flush() async {
            let files = (try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)) ?? []
            for file in files where file.pathExtension == "json" {
                guard let body = try? Data(contentsOf: file) else { continue }
                switch await post(body) {
                case nil, .some(429): return
                default: try? FileManager.default.removeItem(at: file)
                }
            }
        }
    }
}

struct FeedbackSheet: View {
    @Environment(\.murmur) private var palette
    @Environment(\.dismiss) private var dismiss
    @State private var kind = "bug"
    @State private var message = ""
    @State private var email = ""
    @State private var sending = false
    @State private var outcome: Feedback.Outcome?
    @FocusState private var writing: Bool

    private var trimmed: String { message.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var emailOK: Bool {
        let e = email.trimmingCharacters(in: .whitespacesAndNewlines)
        return e.isEmpty || e.range(of: #"^[^\s@]+@[^\s@]+\.[^\s@]+$"#, options: .regularExpression) != nil
    }

    var body: some View {
        NavigationStack {
            Group {
                if let outcome, outcome == .sent || outcome == .queued {
                    done(outcome)
                } else {
                    form
                }
            }
            .background(palette.background)
            .navigationTitle(L("feedback.title"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(outcome == .sent || outcome == .queued ? L("feedback.close") : L("feedback.cancel")) { dismiss() }
                }
                if outcome != .sent && outcome != .queued {
                    ToolbarItem(placement: .confirmationAction) {
                        Button(sending ? L("feedback.sending") : L("feedback.send")) { send() }
                            .disabled(sending || trimmed.count < 10 || !emailOK)
                    }
                }
            }
        }
        .tint(palette.textPrimary)
    }

    private var form: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                Text(L("feedback.intro")).font(.system(size: 15)).foregroundStyle(palette.textSecondary)

                // The three kinds as buttons, as on the desktop.
                HStack(spacing: 8) {
                    ForEach(["bug", "idea", "other"], id: \.self) { k in
                        Button { kind = k } label: {
                            Text(L("feedback.kinds.\(k)")).font(.system(size: 14, weight: .medium))
                                .lineLimit(2).multilineTextAlignment(.center).minimumScaleFactor(0.8)
                                .frame(maxWidth: .infinity, minHeight: 44).padding(.horizontal, 6)
                                .background(kind == k ? palette.textPrimary : palette.fillSubtle, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                                .foregroundStyle(kind == k ? palette.background : palette.textPrimary)
                        }
                        .buttonStyle(.plain)
                        .accessibilityAddTraits(kind == k ? .isSelected : [])
                    }
                }

                VStack(alignment: .leading, spacing: 8) {
                    Text(L("feedback.question.\(kind)")).font(.system(size: 17, weight: .semibold))
                    ZStack(alignment: .topLeading) {
                        if message.isEmpty {
                            Text(L("feedback.placeholder.\(kind)")).foregroundStyle(palette.textSecondary)
                                .padding(.horizontal, 5).padding(.vertical, 8).allowsHitTesting(false)
                        }
                        TextEditor(text: $message).focused($writing).scrollContentBackground(.hidden).frame(minHeight: 150)
                    }
                    .font(.system(size: 16))
                    .padding(8)
                    .background(palette.fillSubtle, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    if !trimmed.isEmpty && trimmed.count < 10 {
                        Text(L("feedback.tooShort")).font(.system(size: 13)).foregroundStyle(palette.textSecondary)
                    }
                }

                VStack(alignment: .leading, spacing: 8) {
                    Text(L("feedback.email")).font(.system(size: 15, weight: .medium))
                    TextField(L("feedback.emailPlaceholder"), text: $email)
                        .keyboardType(.emailAddress).textContentType(.emailAddress)
                        .textInputAutocapitalization(.never).autocorrectionDisabled()
                        .padding(12)
                        .background(palette.fillSubtle, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    // Something isn't working and there's no way to answer: asked for more clearly, still optional.
                    if kind == "bug" && email.trimmingCharacters(in: .whitespaces).isEmpty {
                        Text(L("feedback.emailAsk")).font(.system(size: 13, weight: .medium)).foregroundStyle(palette.textPrimary)
                    } else {
                        Text(L("feedback.emailHint")).font(.system(size: 13)).foregroundStyle(palette.textSecondary)
                    }
                }

                VStack(alignment: .leading, spacing: 6) {
                    Label(L("feedback.goesWith", Feedback.details), systemImage: "icloud.and.arrow.up")
                    Label(L("feedback.never"), systemImage: "lock")
                }
                .font(.system(size: 13)).foregroundStyle(palette.textSecondary)

                if let outcome, outcome == .tooMany || outcome == .refused {
                    Text(outcome == .tooMany ? L("feedback.tooMany") : L("feedback.failed"))
                        .font(.system(size: 14)).foregroundStyle(palette.textPrimary)
                }
            }
            .padding(20)
        }
        .scrollDismissesKeyboard(.interactively)
    }

    private func done(_ outcome: Feedback.Outcome) -> some View {
        VStack(spacing: 12) {
            Image(systemName: outcome == .sent ? "checkmark.circle" : "tray.and.arrow.up").font(.system(size: 44, weight: .light))
            Text(outcome == .sent ? L("feedback.sentTitle") : L("feedback.queuedTitle")).font(.system(size: 20, weight: .semibold))
            Text(outcome == .queued ? L("feedback.queuedText")
                 : email.trimmingCharacters(in: .whitespaces).isEmpty ? L("feedback.sentText") : L("feedback.sentWithEmail"))
                .font(.system(size: 15)).foregroundStyle(palette.textSecondary).multilineTextAlignment(.center)
        }
        .padding(32)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func send() {
        guard let body = Feedback.body(kind: kind, message: message, email: email) else { return }
        writing = false
        sending = true
        Task {
            let result = await Feedback.send(body)
            sending = false
            withAnimation { outcome = result }
            if result == .sent || result == .queued {
                Analytics.track("feedback_sent", ["kind": kind, "queued": result == .queued])
                UINotificationFeedbackGenerator().notificationOccurred(.success)
            }
        }
    }
}
