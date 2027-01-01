import { DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient, QueryCommand, type QueryCommandInput } from "@aws-sdk/lib-dynamodb";

const db = DynamoDBDocumentClient.from(new DynamoDBClient({}));
const page = (key?: QueryCommandInput["ExclusiveStartKey"]) =>
  db.send(new QueryCommand({
    TableName: "Tasks",
    KeyConditionExpression: "ownerId = :id",
    ExpressionAttributeValues: { ":id": "a" },
    ExclusiveStartKey: key,
  }));

export async function evalPresentDirect() {
  eval("");
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // evalPresent Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}
