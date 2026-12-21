using Amazon.DynamoDBv2;
using Amazon.DynamoDBv2.Model;
class Reader {
    async Task Read(Other other) {
        var db = new AmazonDynamoDBClient();
        var request = new QueryRequest { KeyConditionExpression = "id = :id", Limit = 4, TableName = "records" };
        await db.QueryAsync(request);
        await db.ScanAsync(new ScanRequest { TableName = "records" });
        var pages = db.Paginators.Query(request);
        await foreach (var page in pages.Responses) { break; }
        await db.QueryAsync(new QueryRequest { TableName = "records", IndexName = "missing", ConsistentRead = true, FilterExpression = "active = :yes" });
        await db.GetItemAsync(new GetItemRequest { TableName = dynamicName });
        await foreach (var page in db.Paginators.Scan(new ScanRequest { TableName = "records" }).Responses) { Print(page); }
        request.Limit = 100;
        await db.QueryAsync(request);
        await other.QueryAsync(request);
    }
}
