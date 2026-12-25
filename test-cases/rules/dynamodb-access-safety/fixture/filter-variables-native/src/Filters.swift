import AWSDynamoDB

func literal() async throws {
    let db = try DynamoDBClient(region: "example")
    _ = try await db.query(input: QueryInput(filterExpression: "active = :yes", keyConditionExpression: "pk = :pk", tableName: "orders"))
}

func parameter(filter: String) async throws {
    let db = try DynamoDBClient(region: "example")
    _ = try await db.query(input: QueryInput(filterExpression: filter, keyConditionExpression: "pk = :pk", tableName: "orders"))
}

func conditional(openOnly: Bool) async throws {
    let db = try DynamoDBClient(region: "example")
    _ = try await db.query(input: QueryInput(filterExpression: openOnly ? "active = :yes" : nil, keyConditionExpression: "pk = :pk", tableName: "orders"))
}

func requestVariable(filter: String) async throws {
    let db = try DynamoDBClient(region: "example")
    let request = QueryInput(filterExpression: filter, keyConditionExpression: "pk = :pk", tableName: "orders")
    _ = try await db.query(input: request)
}

func paginator(filter: String) async throws {
    let db = try DynamoDBClient(region: "example")
    let pages = db.queryPaginated(input: QueryInput(filterExpression: filter, keyConditionExpression: "pk = :pk", tableName: "orders"))
    for try await page in pages { print(page) }
}

func cleanNil() async throws {
    let db = try DynamoDBClient(region: "example")
    _ = try await db.query(input: QueryInput(filterExpression: nil, keyConditionExpression: "pk = :pk", tableName: "orders"))
}

func cleanNoFilter() async throws {
    let db = try DynamoDBClient(region: "example")
    _ = try await db.query(input: QueryInput(keyConditionExpression: "pk = :pk", tableName: "orders"))
}

func cleanSortKey(filter: String) async throws {
    let db = try DynamoDBClient(region: "example")
    _ = try await db.query(input: QueryInput(filterExpression: filter, keyConditionExpression: "pk = :pk AND sk > :sk", tableName: "orders"))
}

func cleanUnknownKeyCondition(condition: String, filter: String) async throws {
    let db = try DynamoDBClient(region: "example")
    _ = try await db.query(input: QueryInput(filterExpression: filter, keyConditionExpression: condition, tableName: "orders"))
}

func scan(filter: String) async throws {
    let db = try DynamoDBClient(region: "example")
    _ = try await db.scan(input: ScanInput(filterExpression: filter, tableName: "orders"))
}
