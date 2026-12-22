import PostgresNIO

func annotatedFactoryUse(logger: Logger) async throws {
    let annotated: PostgresConnection = makeConnection()
    _ = try await annotated.query("SELECT 1", logger: logger)

    var reassigned: PostgresConnection
    reassigned = makeConnection()
    _ = try await reassigned.query("SELECT 1", logger: logger)
}
