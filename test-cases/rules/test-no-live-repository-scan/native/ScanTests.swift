import Foundation

func makeOwned() -> URL {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    return dir
}

func runScans(unknownRoot: String) throws {
    let fm = FileManager.default
    _ = try fm.contentsOfDirectory(atPath: fm.currentDirectoryPath)
    _ = try fm.contentsOfDirectory(atPath: NSTemporaryDirectory())
    _ = try fm.contentsOfDirectory(atPath: fm.temporaryDirectory.appendingPathComponent(UUID().uuidString).path)
    _ = try fm.contentsOfDirectory(atPath: makeOwned().path)
    _ = try fm.contentsOfDirectory(atPath: "fixtures/sample")
    _ = try fm.contentsOfDirectory(atPath: unknownRoot)
}
