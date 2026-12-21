import AWSDynamoDB
func read(other: Other) async throws {
    let db = try DynamoDBClient(region: "example")
    let request = QueryInput(keyConditionExpression: "id = :id", limit: 4, tableName: "records")
    _ = try await db.query(input: request)
    _ = try await db.scan(input: ScanInput(tableName: "records"))
    let pages = db.queryPaginated(input: request)
    for try await page in pages { print(page) }
    _ = try await db.query(input: QueryInput(indexName: "missing", tableName: "records"))
    _ = try await db.getItem(input: GetItemInput(tableName: dynamicName))
    for try await page in db.scanPaginated(input: ScanInput(tableName: "records")) { break }
    _ = try await other.query(input: request)
}
