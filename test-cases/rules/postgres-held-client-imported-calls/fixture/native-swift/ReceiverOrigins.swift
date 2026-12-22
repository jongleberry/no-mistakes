// Receiver-origin matrix for Swift held-client analysis.
//
// | Origin                  | Example                                        | Expected                    |
// |-------------------------|------------------------------------------------|-----------------------------|
// | Typed parameter         | pool: PostgresClient / optPool: PostgresClient? | proven pool (external-call) |
// | Field / stored property | let client = PostgresClient(...)               | proven pool (external-call) |
// | Constructor             | PostgresNIO.PostgresClient(...)                | proven pool (external-call) |
// | Proven non-pool         | let lock: NSLock (Foundation) / conn.query     | clean                       |
// | Factory                 | let other = makeClient(); other.query(...)     | unanalyzable                |
// | Import                  | ExternalRegistry.sharedPool.withConnection     | unanalyzable                |
// | Protocol / Any / Alias  | any PoolProtocol / Any / PoolAlias             | unanalyzable                |
// | Untyped                 | let u = makeClient(); u.withConnection         | unanalyzable                |
// | Same-named non-driver   | let mock = MockPostgresClient()                | unanalyzable                |

import Foundation
import PostgresNIO
import Courier

protocol PoolProtocol {}
typealias PoolAlias = PostgresClient

final class ReceiverOriginStore {
    let realClient = PostgresClient(configuration: "postgres://example.invalid/real")
    let qualifiedClient = PostgresNIO.PostgresClient(configuration: "postgres://example.invalid/q")
    let mockClient = MockPostgresClient(configuration: "postgres://example.invalid/mock")
    let lock: NSLock = NSLock()
    let proto: any PoolProtocol

    func fieldAndMockOrigins() async throws {
        try await realClient.withConnection { conn in
            try await conn.query("select 1")
            let other = makeClient()
            try await other.query("select 1")
            try await Courier.send()
        }

        try await mockClient.withConnection { _ in
            try await Courier.send()
        }

        try await lock.withConnection { _ in
            try await Courier.send()
        }

        try await proto.withConnection { _ in
            try await Courier.send()
        }
    }
}

func paramAndConstructorOrigins(
    optPool: PostgresClient?,
    pProto: any PoolProtocol,
    pAny: Any,
    pAlias: PoolAlias
) async throws {
    try await optPool.withConnection { _ in
        try await Courier.send()
    }

    let qualified = PostgresNIO.PostgresClient(configuration: "postgres://example.invalid/q")
    try await qualified.withConnection { _ in
        try await Courier.send()
    }

    try await pProto.withConnection { _ in }
    try await pAny.withConnection { _ in }
    try await pAlias.withConnection { _ in }
    try await ExternalRegistry.sharedPool.withConnection { _ in }
}
