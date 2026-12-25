import { DynamoDBClient, GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

declare const bus: { send(event: unknown): void };
declare const expose: (value: unknown) => void;
declare const otherRegion: string;

// 1. Map with get + if (!db) + set
const mapGetPool = new Map<string, DynamoDBClient>();
export function readMapGet(region: string) {
  let db = mapGetPool.get(region);
  if (!db) {
    db = new DynamoDBClient({ region });
    mapGetPool.set(region, db);
  }
  db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }));
  db.send(new ScanCommand({ TableName: "Books" }));
}

// 2. Map with has + set + get (without ! and with early return)
const mapHasPool = new Map<string, DynamoDBClient>();
export function readMapHas(region: string) {
  if (!mapHasPool.has(region)) {
    mapHasPool.set(region, new DynamoDBClient({ region }));
  }
  mapHasPool.get(region)!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
  mapHasPool.get(region).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "3" } } }));
  mapHasPool.get(region).send(new ScanCommand({ TableName: "Books" }));
}

function getFromMapEarly(region: string) {
  if (mapHasPool.has(region)) {
    return mapHasPool.get(region)!;
  }
  const created = new DynamoDBClient({ region });
  mapHasPool.set(region, created);
  return created;
}
getFromMapEarly("us-east-1").send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "4" } } }));
getFromMapEarly("us-east-1").send(new ScanCommand({ TableName: "Books" }));

// 3. Record / plain object with get + if (!db) + assign
const recPool: Record<string, DynamoDBClient> = {};
export function readRecord(region: string) {
  let db = recPool[region];
  if (!db) {
    db = new DynamoDBClient({ region });
    recPool[region] = db;
  }
  db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "5" } } }));
  db.send(new ScanCommand({ TableName: "Books" }));
}

// 4. Record with ??= and if (!cache[region])
const recCoalesce: Record<string, DynamoDBClient> = {};
function getRecCoalesce(region: string) {
  return (recCoalesce[region] ??= new DynamoDBClient({ region }));
}
export function readRecordCoalesce(region: string) {
  recCoalesce[region] ??= new DynamoDBClient({ region });
  recCoalesce[region].send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "6" } } }));
  recCoalesce[region].send(new ScanCommand({ TableName: "Books" }));
  getRecCoalesce(region).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "6b" } } }));
  (recCoalesce[region] ??= new DynamoDBClient({ region })).send(
    new GetItemCommand({ TableName: "Books", Key: { id: { S: "6c" } } }),
  );
}

const recIf: Record<string, DynamoDBClient> = {};
export function readRecordIf(region: string) {
  if (!recIf[region]) {
    recIf[region] = new DynamoDBClient({ region });
  }
  recIf[region].send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "7" } } }));
  recIf[region].send(new ScanCommand({ TableName: "Books" }));
}

// Counter-cases (must stay unresolved)
const badMap = new Map<string, { send(cmd: unknown): void }>();
export function readBadMap(region: string) {
  let db = badMap.get(region);
  if (!db) {
    db = new DynamoDBClient({ region });
    badMap.set(region, db);
  }
  badMap.set("other", bus);
  db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u1" } } }));
}

const badRec: Record<string, { send(cmd: unknown): void }> = {};
export function readBadRecord(region: string) {
  badRec[region] ??= new DynamoDBClient({ region });
  badRec["other"] = bus;
  badRec[region].send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u2" } } }));
}

export function readWrongKey(region: string) {
  if (!mapHasPool.has(region)) {
    mapHasPool.set(region, new DynamoDBClient({ region }));
  }
  mapHasPool.get(otherRegion).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u3" } } }));
  mapHasPool.delete(region);
  mapHasPool.get(region).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u4" } } }));
}

export function readMutatedKey(region: string) {
  let k = region;
  if (!mapHasPool.has(k)) {
    mapHasPool.set(k, new DynamoDBClient({ region: k }));
  }
  k = otherRegion;
  mapHasPool.get(k).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u5" } } }));
}

const escapedRec: Record<string, DynamoDBClient> = {};
expose(escapedRec);
export function readEscapedRec(region: string) {
  escapedRec[region] ??= new DynamoDBClient({ region });
  escapedRec[region].send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u6" } } }));
}
