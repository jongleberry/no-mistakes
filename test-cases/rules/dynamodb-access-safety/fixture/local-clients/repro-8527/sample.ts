import { DynamoDBClient, GetItemCommand } from "@aws-sdk/client-dynamodb";
let cached: DynamoDBClient | undefined;
let last: string | undefined;
function make(region: string) {
  if (cached && last === region) return cached;
  cached = new DynamoDBClient({ region });
  last = region;
  return cached;
}
const pool = new Map<string, DynamoDBClient>();
export function read(region: string) {
  make(region).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }));
  let db = pool.get(region);
  if (!db) {
    db = new DynamoDBClient({ region });
    pool.set(region, db);
  }
  return db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
}
