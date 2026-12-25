import PostgresNIO
import Courier

func confirm(pool: PostgresClient, done: EventLoopPromise<Void>) async throws {
    try await pool.withConnection { conn in
        try await conn.query("select 1")
        try await Courier.send() // reported: external-call
    }
    done.succeed(())
}

func confirmLater(pool: PostgresClient, done: EventLoopPromise<Void>) async throws {
    try await pool.withConnection { conn in
        try await conn.query("select 1")
    }
    try await Courier.send() // quiet: the connection is back in the pool
    done.succeed(())
}
