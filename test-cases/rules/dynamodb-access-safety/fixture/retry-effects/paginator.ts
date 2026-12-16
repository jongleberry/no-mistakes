import { DynamoDBClient, paginateQuery, ScanCommand, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
const input = { TableName: "orders" };
(() => {
  var pages = paginateQuery({ client, extra: (x) => x, nested: client.send(new ScanCommand(input)) }, input);
})();
