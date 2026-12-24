import Foundation
import XCTest
@testable import Demo

final class SaverTests: XCTestCase {
    let done: Result<Void, Error> = .success(Void())

    func testSave() throws {
        done.map { _ in Void() }
        throw XCTSkip("later")
    }

    func testReport() {
        let saver = Saver()
        let first = saver.report(.success(Void()), as: "saved")
        XCTAssertEqual(first, "saved")
        XCTAssertFalse(first.isEmpty)
    }

    func testReportAgain() {
        let saver = Saver()
        let first = saver.report(.success(Void()), as: "saved")
        XCTAssertEqual(first, "saved")
        XCTAssertFalse(first.isEmpty)
    }

    func testFiles() throws {
        let files = try FileManager.default.contentsOfDirectory(atPath: FileManager.default.currentDirectoryPath)
        XCTAssertFalse(files.isEmpty)
    }
}
