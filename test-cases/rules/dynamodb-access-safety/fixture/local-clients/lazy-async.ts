import { DynamoDBClient, GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

declare const bus: { send(event: unknown): void };

// 1. Async factory with await (lazy let cache)
let asyncCached: DynamoDBClient | undefined;
async function getAsyncClient(region: string) {
  if (asyncCached) return asyncCached;
  asyncCached = new DynamoDBClient({ region });
  return asyncCached;
}
export async function readAsyncFactory(region: string) {
  const client = await getAsyncClient(region);
  client.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }));
  client.send(new ScanCommand({ TableName: "Books" }));
  (await getAsyncClient(region)).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
}

// 2. Cached Promise<DynamoDBClient> in module variable
let pending: Promise<DynamoDBClient> | undefined;
function getPending() {
  if (!pending) {
    pending = Promise.resolve(new DynamoDBClient({}));
  }
  return pending;
}
export async function readCachedPromise() {
  const db = await getPending();
  db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "3" } } }));
  db.send(new ScanCommand({ TableName: "Books" }));
}

// 3. Cached Promise<DynamoDBClient> in Map
const promisePool = new Map<string, Promise<DynamoDBClient>>();
export async function readPromiseMap(region: string) {
  let p = promisePool.get(region);
  if (!p) {
    p = getAsyncClient(region);
    promisePool.set(region, p);
  }
  const db = await p;
  db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "4" } } }));
  db.send(new ScanCommand({ TableName: "Books" }));
}

// 4. Cached Promise<DynamoDBClient> in Record
const promiseRec: Record<string, Promise<DynamoDBClient>> = {};
export async function readPromiseRecord(region: string) {
  promiseRec[region] ??= getAsyncClient(region);
  (await promiseRec[region]).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "5" } } }));
  (await promiseRec[region]).send(new ScanCommand({ TableName: "Books" }));
}

// Counter-cases (must stay unresolved)
export function missingAwait(region: string) {
  (getAsyncClient(region) as unknown as DynamoDBClient).send(
    new GetItemCommand({ TableName: "Books", Key: { id: { S: "u1" } } }),
  );
  (getPending() as unknown as DynamoDBClient).send(
    new GetItemCommand({ TableName: "Books", Key: { id: { S: "u2" } } }),
  );
}

let badPending: Promise<{ send(cmd: unknown): void }> | undefined;
function fillBadPending() {
  badPending = Promise.resolve(new DynamoDBClient({}));
  badPending = Promise.resolve(bus);
}
void fillBadPending;
export async function readBadPending() {
  if (!badPending) {
    badPending = Promise.resolve(new DynamoDBClient({}));
  }
  (await badPending).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u3" } } }));
}

let unguardedPending: Promise<DynamoDBClient> | undefined;
function initUnguardedPending() {
  unguardedPending = Promise.resolve(new DynamoDBClient({}));
}
void initUnguardedPending;
export async function readUnguardedPending() {
  (await unguardedPending).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u4" } } }));
}

const mixedPromiseMap = new Map<string, DynamoDBClient | Promise<DynamoDBClient>>();
mixedPromiseMap.set("sync", new DynamoDBClient({}));
mixedPromiseMap.set("async", Promise.resolve(new DynamoDBClient({})));
export async function readMixedPromiseMap() {
  (await mixedPromiseMap.get("async")!).send(
    new GetItemCommand({ TableName: "Books", Key: { id: { S: "u5" } } }),
  );
}
