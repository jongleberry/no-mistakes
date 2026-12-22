import PostgresNIO
import Courier

let topExecClient = PostgresClient(configuration: "postgres://example.invalid/top")

try await topExecClient.withConnection { _ in
    try await Courier.send()
}

final class LifecycleStore {
    let client: PostgresClient

    init(pool: PostgresClient) async throws {
        self.client = pool
        try await pool.withConnection { _ in
            try await Courier.send()
        }
    }

    deinit {
        let conn = client.leaseConnection()
        Courier.send()
        conn.close()
    }
}

func dynamicReceiverWithDriver() async throws {
    try await getClient().withConnection { _ in
        try await Courier.send()
    }
    let conn = try await getClient().leaseConnection()
    try await conn.close()
}
