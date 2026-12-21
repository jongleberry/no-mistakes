import AWSDynamoDB
struct DynamoDBClient {
    func scan(input: ScanInput) {}
}
func read() {
    let db = DynamoDBClient()
    db.scan(input: ScanInput(tableName: "records"))
}
