const { DynamoDBClient, ScanCommand } = require("@aws-sdk/client-dynamodb");
const { ScanCommand: OtherScan } = require("other-aws-sdk");

const client = new DynamoDBClient({});

async function runCjsScan(otherClient) {
  await otherClient.send(new OtherScan({ TableName: "orders" }));
  return client.send(new ScanCommand({ TableName: "orders" }));
}

module.exports = { runCjsScan };
