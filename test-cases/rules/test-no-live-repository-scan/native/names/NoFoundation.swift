import XCTestSupport

func scan() throws {
    let fm = FileManager.default
    _ = try fm.contentsOfDirectory(atPath: fm.currentDirectoryPath)
}
