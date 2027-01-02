import Foundation

func decode(_ path: String) throws -> String? {
    let url = URL(fileURLWithPath: path)
    return String(data: try Data(contentsOf: url), encoding: .utf8)
}

func legacy(_ path: String) -> NSData? {
    _ = String(describing: path)
    _ = NSString(string: "unused")
    _ = NSData()
    return NSData(contentsOfFile: path)
}

func locate(_ path: String) throws -> URL {
    if !path.isEmpty { return URL(fileURLWithPath: path) }
    throw CocoaError(.fileNoSuchFile)
}

func describe(_ path: String) -> String {
    return display(path)
}

func readLabelled(trace: Bool = false, from path: String = "Inputs/Default.swift") throws -> String {
    return try String(contentsOfFile: path, encoding: .utf8)
}

func throughDelegate(_ path: String) throws -> String {
    return try readLabelled(from: path)
}
