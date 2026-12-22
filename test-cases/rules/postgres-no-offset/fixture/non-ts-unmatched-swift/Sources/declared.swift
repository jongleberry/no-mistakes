import PostgresNIO

class DeclaredTypeUse {
    var property: DatabaseCommand

    func run(parameter: DatabaseCommand, client: PostgresClient, logger: Logger) async throws {
        _ = try await parameter.query("SELECT 1", logger: logger)

        let created: DatabaseCommand = makeCommand()
        _ = try await created.query("SELECT 1", logger: logger)

        _ = try await property.query("SELECT 1", logger: logger)
    }
}
