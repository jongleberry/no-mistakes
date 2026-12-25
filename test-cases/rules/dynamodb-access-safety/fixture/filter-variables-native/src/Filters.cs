using Amazon.DynamoDBv2;
using Amazon.DynamoDBv2.Model;

class Filters {
    async Task Literal() {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = "active = :yes" });
    }

    async Task Parameter(string filter) {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = filter });
    }

    async Task Conditional(bool openOnly) {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = openOnly ? "active = :yes" : null });
    }

    async Task RequestVariable(string filter) {
        var db = new AmazonDynamoDBClient();
        var request = new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = filter };
        await db.QueryAsync(request);
    }

    async Task Paginator(string filter) {
        var db = new AmazonDynamoDBClient();
        var pages = db.Paginators.Query(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = filter });
        await foreach (var page in pages.Responses) { Print(page); }
    }

    async Task CleanNull() {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = null });
    }

    async Task CleanNoFilter() {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk" });
    }

    async Task CleanSortKey(string filter) {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk AND sk > :sk", FilterExpression = filter });
    }

    async Task CleanUnknownKeyCondition(string condition, string filter) {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = condition, FilterExpression = filter });
    }

    async Task Scan(string filter) {
        var db = new AmazonDynamoDBClient();
        await db.ScanAsync(new ScanRequest { TableName = "orders", FilterExpression = filter });
    }

    async Task CastValue(string filter) {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = (string?)filter });
    }

    async Task ForgivenValue(string filter) {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = (filter!) });
    }

    async Task CleanForgivenNull() {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = null! });
    }

    async Task CleanDefault() {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = default });
    }

    async Task CleanForgivenDefault() {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = default! });
    }

    async Task CleanTypedDefault() {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = default(string) });
    }

    async Task CleanParenthesizedNull() {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = (null) });
    }

    async Task CleanCastNull() {
        var db = new AmazonDynamoDBClient();
        await db.QueryAsync(new QueryRequest { TableName = "orders", KeyConditionExpression = "pk = :pk", FilterExpression = (string?)null });
    }
}
