import { DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient, QueryCommand, type QueryCommandInput } from "@aws-sdk/lib-dynamodb";

const db = DynamoDBDocumentClient.from(new DynamoDBClient({}));
const page = (size: number, key?: QueryCommandInput["ExclusiveStartKey"]) =>
  db.send(new QueryCommand({
    TableName: "Tasks",
    KeyConditionExpression: "ownerId = :id",
    ExpressionAttributeValues: { ":id": "a" },
    Limit: size,
    ExclusiveStartKey: key,
  }));

export async function caught(early: boolean) {
  while (true) {
    const res = await page(10);
    try {
      if (early) throw Error();
      await page(10, res.LastEvaluatedKey);
    } catch {
      return res.Items;
    }
    break;
  }
}

export async function skipped(early: boolean) {
  const res = await page(10);
  do {
    if (early) continue;
    await page(10, res.LastEvaluatedKey);
  } while (false);
  return res.Items;
}

export async function retry(again: () => boolean) {
  const res = await page(10);
  while (true) {
    if (again()) continue;
    await page(10, res.LastEvaluatedKey);
    break;
  }
  return res.Items;
}
