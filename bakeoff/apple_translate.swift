// Apple's Translation framework on the same lines, for comparison (macOS 26, ja-en assets installed).
// Writes results/translate/apple.json in translate.py's format. Run from bakeoff/ after translate.py:
//     swiftc -parse-as-library -O apple_translate.swift -o /tmp/apple_translate && /tmp/apple_translate
import Foundation
import Translation

@main struct AppleTranslate {
    static func main() async throws {
        let start = Date()
        let session = TranslationSession(installedSource: Locale.Language(identifier: "ja"), target: Locale.Language(identifier: "en"))
        _ = try await session.translate("おはよう。")
        let load = Date().timeIntervalSince(start)
        var runs: [String: Any] = [:]
        let sources = ["captions": "results/translate/captions.json", "asr": "results/asr-drstone01-clips.json"]
        for (source, path) in sources {
            let lines = try JSONDecoder().decode([String].self, from: Data(contentsOf: URL(fileURLWithPath: path)))
            var out: [String] = [], times: [Double] = []
            for line in lines {
                let t = Date()
                out.append((try? await session.translate(line).targetText) ?? "")  // throws on lines with nothing to translate
                times.append(Date().timeIntervalSince(t))
            }
            times.sort()
            runs["\(source)-ctx0"] = ["median_s": times[times.count / 2], "p90_s": times[times.count * 9 / 10], "translations": out]
            print(source, "median", times[times.count / 2], "p90", times[times.count * 9 / 10])
        }
        let result: [String: Any] = ["load_s": load, "runs": runs]
        try JSONSerialization.data(withJSONObject: result, options: [.prettyPrinted]).write(to: URL(fileURLWithPath: "results/translate/apple.json"))
    }
}
