import Foundation

protocol CameraLink {
    func leaseConnection() async throws -> CameraSession
}

// A camera session, not a PostgresNIO connection.
final class Camera {
    let link: CameraLink

    init(link: CameraLink) {
        self.link = link
    }

    func snap() async throws {
        let session = try await link.leaseConnection()
        try await session.capture()
    }
}
