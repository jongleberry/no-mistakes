import struct PostgresNIO.PostgresRow

protocol TenantSource {
    func leaseConnection() async throws -> TenantConnection
}

final class Tenants {
    let source: TenantSource

    init(source: TenantSource) {
        self.source = source
    }

    func names() async throws -> [PostgresRow] {
        let connection = try await source.leaseConnection()
        return try await connection.rows()
    }
}
