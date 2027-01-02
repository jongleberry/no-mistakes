import Foundation

func display(_ path: String) throws -> Data {
    return try Data(contentsOf: URL(fileURLWithPath: path))
}
