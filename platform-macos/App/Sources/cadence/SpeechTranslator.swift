// Speak one language, get the other: English in, Spanish out, and the reverse.
//
// Apple's Translation framework does the work on this Mac; Cadence itself still makes no network
// calls. macOS downloads the two languages once, from System Settings. Whisper's own
// "translate" mode was tried first (21 Dec 2026): it can only write English, left one of nine
// Spanish test clips untranslated and turned "platform nine" into "9 am".

import Foundation
import NaturalLanguage
#if canImport(Translation)
import Translation
#endif

enum SpeechTranslator {
    /// The Left-Option choice that turns this on. The core never sees it; it hears `spoken`.
    static let choice = "translate"
    static let spoken = "en+es"

    /// Translating without a window needs macOS 26.
    static var available: Bool {
#if canImport(Translation) && compiler(>=6.2)
        if #available(macOS 26.0, *) { return true }
#endif
        return false
    }

    /// Which way to translate. The engine heard the language; the words are only a fallback,
    /// because a short phrase ("No, normal") reads as either.
    static func direction(of text: String, heard: String? = nil) -> (from: String, to: String) {
        if heard == "es" { return ("es", "en") }
        if heard == "en" { return ("en", "es") }
        let recognizer = NLLanguageRecognizer()
        recognizer.languageConstraints = [.english, .spanish]
        recognizer.processString(text)
        return recognizer.dominantLanguage == .spanish ? ("es", "en") : ("en", "es")
    }

    /// Blocks the calling queue. Never call on main: Apple's session needs main free, so it
    /// would only ever time out. Nil when it cannot translate or takes
    /// longer than `timeout`; the caller then keeps the words as spoken.
    static func translate(_ text: String, heard: String? = nil, timeout: TimeInterval = 10) -> String? {
        dispatchPrecondition(condition: .notOnQueue(.main))
#if canImport(Translation) && compiler(>=6.2)
        if #available(macOS 26.0, *) {
            let way = direction(of: text, heard: heard)
            let box = ResultBox()
            let done = DispatchSemaphore(value: 0)
            let task = Task.detached(priority: .userInitiated) {
                defer { done.signal() }
                let session = TranslationSession(
                    installedSource: Locale.Language(identifier: way.from),
                    target: Locale.Language(identifier: way.to))
                do { box.set(try await session.translate(text).targetText) } catch {
                    // The reason only, never the words.
                    FileHandle.standardError.write(Data("translation failed: \(error)\n".utf8))
                }
            }
            if done.wait(timeout: .now() + timeout) == .timedOut {
                task.cancel()
                FileHandle.standardError.write(Data("translation timed out\n".utf8))
                return nil
            }
            return box.value.flatMap { $0.isEmpty ? nil : $0 }
        }
#endif
        return nil
    }

    /// Are both directions downloaded? Calls back on main.
    static func checkInstalled(_ done: @escaping (Bool) -> Void) {
#if canImport(Translation) && compiler(>=6.2)
        if #available(macOS 26.0, *) {
            Task.detached {
                let en = Locale.Language(identifier: "en"), es = Locale.Language(identifier: "es")
                let there = await LanguageAvailability().status(from: en, to: es) == .installed
                let back = await LanguageAvailability().status(from: es, to: en) == .installed
                DispatchQueue.main.async { done(there && back) }
            }
            return
        }
#endif
        DispatchQueue.main.async { done(false) }
    }

    private final class ResultBox: @unchecked Sendable {
        private let lock = NSLock()
        private var stored: String?
        func set(_ v: String?) { lock.lock(); stored = v; lock.unlock() }
        var value: String? { lock.lock(); defer { lock.unlock() }; return stored }
    }
}
