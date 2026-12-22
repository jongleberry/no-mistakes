import { DynamoDBClient, GetItemCommand } from "@aws-sdk/client-dynamodb";

const raw = new DynamoDBClient({});

export function evalScope() {
  eval("0");
  const local = { east: raw };
  local.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "25" } } }));
}
