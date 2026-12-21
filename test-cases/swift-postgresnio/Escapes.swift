import PostgresNIO

func run(client: PostgresConnection) async throws {
    try await client.query(#"SELECT 1 -- comment\#nOFFSET 10"#)
    try await client.query(##"""
        SELECT 2 -- \#n\##nOFFSET 20

        LIMIT 1
        """##)
}
