import LocalDatabase

func imported() async throws {
    try await shared.query("SELECT 1")
}
