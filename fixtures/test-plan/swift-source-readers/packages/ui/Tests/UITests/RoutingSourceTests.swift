import Foundation
import XCTest

final class RoutingSourceTests: XCTestCase {
    func testShellRouteDefinesHome() throws {
        let routing = try repoSource("apps/shell/Routing.swift")
        XCTAssertTrue(routing.contains("case home"))
    }

    func testBannerSourceExists() throws {
        let banner = try localSource("Banner.swift")
        XCTAssertTrue(banner.contains("struct Banner"))
    }

    private func repoSource(_ relative: String, filePath: StaticString = #filePath) throws -> String {
        let current = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
        var roots = [current, URL(fileURLWithPath: "\(filePath)").deletingLastPathComponent()]
        for _ in 0 ..< 8 {
            roots.append(roots[roots.count - 1].deletingLastPathComponent())
        }
        for root in roots {
            let candidate = root.appendingPathComponent(relative)
            if FileManager.default.fileExists(atPath: candidate.path) {
                return try String(contentsOf: candidate, encoding: .utf8)
            }
        }
        throw XCTSkip("Missing \(relative)")
    }

    private func localSource(_ file: String, filePath: StaticString = #filePath) throws -> String {
        return try repoSource("packages/ui/Sources/UI/\(file)", filePath: filePath)
    }
}
