import Courier

func dynamicReceiverWithoutDriver() async throws {
    try await getClient().withConnection { _ in
        try await Courier.send()
    }
    let conn = try await getClient().leaseConnection()
    try await Courier.send()
    try await conn.close()
}
