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

async function read() {
  const { Items: rows, LastEvaluatedKey: cursor } = await page(10);
  console.log(rows);
  const { Items, LastEvaluatedKey } = await page(10, cursor);
  console.log(Items, LastEvaluatedKey);
}

read();

async function sometimesStops(early: boolean) {
  const res = await page(10);
  if (early) return res.Items;
  await page(10, res.LastEvaluatedKey);
}

type Options = { size: number; key?: QueryCommandInput["ExclusiveStartKey"] };
const byOptions = ({ size, key }: Options) =>
  db.send(new QueryCommand({
    TableName: "Tasks",
    KeyConditionExpression: "ownerId = :id",
    ExpressionAttributeValues: { ":id": "a" },
    Limit: size,
    ExclusiveStartKey: key,
  }));

async function readOptions() {
  const res = await byOptions({ size: 10 });
  console.log(res.Items);
  await byOptions({ size: 10, key: res.LastEvaluatedKey });
}
