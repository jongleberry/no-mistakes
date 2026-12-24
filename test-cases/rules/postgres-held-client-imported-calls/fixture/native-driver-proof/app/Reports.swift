import PostgresKit

protocol ReportSource {
    func leaseConnection() async throws -> ReportConnection
}

func readReport(source: ReportSource) async throws -> String {
    let connection = try await source.leaseConnection()
    return try await connection.text()
}
