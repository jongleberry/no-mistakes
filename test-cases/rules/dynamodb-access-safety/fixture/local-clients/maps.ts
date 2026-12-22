import { DynamoDBClient, GetItemCommand, QueryCommand, ScanCommand } from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient } from "@aws-sdk/lib-dynamodb";

declare const bus: { send(event: unknown): void };
declare const dynamicCmd: unknown;
declare const expose: (value: unknown) => void;
declare const entries: Array<[string, DynamoDBClient]>;
declare const flag: boolean;

// Inline GetItemCommand inputs so client resolution is tested directly.
const raw = new DynamoDBClient({});

// Proven Maps
const pool = new Map([["east", new DynamoDBClient({})]]);
const populated = new Map<string, DynamoDBClient>();
populated.set("east", new DynamoDBClient({}));
const chained = new Map<string, DynamoDBDocumentClient>();
chained.set("east", DynamoDBDocumentClient.from(raw)).set("west", DynamoDBDocumentClient.from(raw));
const asConstMap = new Map([["east", new DynamoDBClient({})]] as const);

// Proven guarded, non-null, and optional-chain uses
const a = pool.get("east");
if (a) a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }));
if (a !== undefined) a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
if (a != null) a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "3" } } }));
if (typeof a !== "undefined") a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "4" } } }));
if (a && flag) a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "5" } } }));
if (a instanceof DynamoDBClient) a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "6" } } }));
if (Boolean(a)) a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "7" } } }));
a && a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "8" } } }));
a ? a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "9" } } })) : null;
!a ? null : a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "10" } } }));
(a ?? raw).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "11" } } }));

function earlyReturn() {
  const db = populated.get("east");
  if (!db) return;
  db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "12" } } }));
}
function earlyThrow() {
  const db = chained.get("west");
  if (db === undefined) throw new Error("missing");
  db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "13" } } }));
}
function earlyCompound() {
  const db = asConstMap.get("east");
  if (!db || !flag) return;
  db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "14" } } }));
}
earlyReturn();
earlyThrow();
earlyCompound();

// Non-null assertions and optional chaining
pool.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "15" } } }));
const nn = pool.get("east")!;
nn.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "16" } } }));
a!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "17" } } }));
pool.get("east")?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "18" } } }));
a?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "19" } } }));
pool.get("east")?.query({ TableName: "Books", KeyConditionExpression: "pk = :p", Limit: 1 });

// Paginated optional-chain call still tracks LastEvaluatedKey
export async function paginatedOptional() {
  const res = await pool.get("east")?.send(
    new QueryCommand({ TableName: "Books", KeyConditionExpression: "pk = :p" }),
  );
  return res;
}

// Failing twins on resolved Map clients (must report scan / unresolved command)
if (a) {
  a.send(new ScanCommand({ TableName: "Books" }));
  a.send(dynamicCmd);
}
pool.get("east")?.send(new ScanCommand({ TableName: "Books" }));

// Rejected Map lookups (must stay unresolved)
pool.get("east").send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u1" } } }));
a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u2" } } }));
if (a !== null) a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u3" } } }));
(pool.get("east") as DynamoDBClient).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u4" } } }));
a.send?.(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u5" } } }));

let letPool = new Map([["east", new DynamoDBClient({})]]);
letPool.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u6" } } }));
var varPool = new Map([["east", new DynamoDBClient({})]]);
varPool.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u7" } } }));
const mixedMap = new Map<string, unknown>([
  ["east", new DynamoDBClient({})],
  ["bus", bus],
]);
mixedMap.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u8" } } }));
const spreadMap = new Map([...entries]);
spreadMap.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u9" } } }));
const dynMap = new Map(entries);
dynMap.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u10" } } }));
const badSet = new Map<string, unknown>([["east", new DynamoDBClient({})]]);
badSet.set("bus", bus);
badSet.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u11" } } }));

export const exportedPool = new Map([["east", new DynamoDBClient({})]]);
exportedPool.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u12" } } }));
const escapedArg = new Map([["east", new DynamoDBClient({})]]);
expose(escapedArg);
escapedArg.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u13" } } }));
const escapedAlias = new Map([["east", new DynamoDBClient({})]]);
const poolAlias = escapedAlias;
poolAlias.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u14" } } }));
escapedAlias.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u15" } } }));
function escapedReturn() {
  const local = new Map([["east", new DynamoDBClient({})]]);
  local.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u16" } } }));
  return local;
}
escapedReturn();
const escapedSetResult = new Map([["east", new DynamoDBClient({})]]);
const saved = escapedSetResult.set("west", new DynamoDBClient({}));
void saved;
escapedSetResult.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u17" } } }));
const bracketSet = new Map([["east", new DynamoDBClient({})]]);
bracketSet["set"]("west", new DynamoDBClient({}));
bracketSet.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u18" } } }));
const forEachPool = new Map([["east", new DynamoDBClient({})]]);
forEachPool.forEach(() => {});
forEachPool.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u19" } } }));

// Narrowed let reassigned or captured-mutated before use
function reassignedAfterGuard() {
  let db = pool.get("east");
  if (db) {
    db = undefined;
    db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u20" } } }));
  }
}
function capturedMutation() {
  let db = pool.get("east");
  const clobber = () => {
    db = undefined;
  };
  if (db) {
    clobber();
    db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u21" } } }));
  }
}
reassignedAfterGuard();
capturedMutation();

// Shadowed Map class (unrelated, must stay clean)
function shadowedMap() {
  class Map {
    constructor(_x: unknown[]) {}
    get(_k: string) {
      return bus;
    }
  }
  const fake = new Map([["east", new DynamoDBClient({})]]);
  fake.get("east").send({ event: "ok" });
}
shadowedMap();

// Unrelated non-DynamoDB Map (must stay clean)
const busMap = new Map([["a", bus]]);
busMap.get("a")?.send({ event: "created" });

// Unproven Map receivers with non-SDK dynamic command must still stay unresolved
pool.get("east").send(dynamicCmd);
escapedArg.get("east")!.send(dynamicCmd);
letPool.get("east")!.send(dynamicCmd);
const basePool = new Map([["east", new DynamoDBClient({})]]);
const copiedPool = new Map(basePool);
copiedPool.get("east")!.send(dynamicCmd);
