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

func changedPath(fakeFS: FakeFS) throws {
    let fm = FileManager.default
    var root = makeOwned().path
    root = fm.currentDirectoryPath
    _ = try fm.contentsOfDirectory(atPath: root)
    if root.isEmpty { root = makeOwned().path }
    _ = try fm.contentsOfDirectory(atPath: root)
    _ = try fakeFS.contentsOfDirectory(atPath: "src")
    _ = try fm.contentsOfDirectory(atPath: "\(makeOwned().path)/out")
    _ = try fm.contentsOfDirectory(atPath: fm.temporaryDirectory.appendingPathComponent("\(root)").path)
}

func inspect(_ manager: Foundation.FileManager, other: FakeFS) throws {
    _ = try manager.contentsOfDirectory(atPath: ".")
    _ = try other.contentsOfDirectory(atPath: ".")
}

func forwardManager(_ manager: Foundation.FileManager) -> Foundation.FileManager {
    return manager
}

func forwardFake(_ fake: FakeFS) -> FakeFS {
    return fake
}

func scanThroughForwardedHelper() throws {
    let fm = forwardManager(FileManager.default)
    _ = try fm.contentsOfDirectory(atPath: FileManager.default.currentDirectoryPath)
    let fake = forwardFake(FakeFS())
    _ = try fake.contentsOfDirectory(atPath: FileManager.default.currentDirectoryPath)
}
