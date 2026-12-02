// reel-ocr <image>... : prints one line per image (same order) with its on-screen text joined by " / ".
// Build: swiftc -O ocr/reel-ocr.swift -o ~/.local/bin/reel-ocr
import Foundation
import Vision

for path in CommandLine.arguments.dropFirst() {
    var text = ""
    let req = VNRecognizeTextRequest { req, _ in
        let obs = (req.results as? [VNRecognizedTextObservation]) ?? []
        // Vision's origin is bottom-left: sort top-to-bottom so lines read in order.
        text = obs.sorted { $0.boundingBox.maxY > $1.boundingBox.maxY }
            .compactMap { $0.topCandidates(1).first?.string }
            .joined(separator: " / ")
    }
    req.recognitionLevel = .accurate
    req.usesLanguageCorrection = true
    try? VNImageRequestHandler(url: URL(fileURLWithPath: path)).perform([req])
    print(text.replacingOccurrences(of: "\n", with: " "))
}
