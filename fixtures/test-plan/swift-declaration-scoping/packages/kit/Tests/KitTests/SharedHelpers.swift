import Foundation

struct SharedRecord {
    private(set) var sharedToken = "tok"
}

extension SharedRecord {
    func describeRecord() -> String {
        let localPiece = sharedToken
        return localPiece
    }
}

func makeSharedBanner() -> String {
    "banner"
}

private func hiddenHelper() -> String {
    "hidden"
}
