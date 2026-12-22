import { DynamoDBClient, GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

declare const bus: { send(event: unknown): void };
declare const flag: boolean;

// 1. let starting undefined (implicit) + if (!client)
let letUndef: DynamoDBClient | undefined;
function getLetUndef() {
  if (!letUndef) {
    letUndef = new DynamoDBClient({});
  }
  return letUndef;
}
getLetUndef().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }));
getLetUndef().send(new ScanCommand({ TableName: "Books" }));

// 2. let starting null + if (client) return client (early return)
let letNull: DynamoDBClient | null = null;
function getLetNull() {
  if (letNull) return letNull;
  letNull = new DynamoDBClient({});
  return letNull;
}
getLetNull().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
getLetNull().send(new ScanCommand({ TableName: "Books" }));

// 3. var starting undefined + ??=
var varNullish: DynamoDBClient | undefined = undefined;
function getVarNullish() {
  varNullish ??= new DynamoDBClient({});
  return varNullish;
}
getVarNullish().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "3" } } }));
getVarNullish().send(new ScanCommand({ TableName: "Books" }));

// 4. var starting null + ||= (expression return)
var varOr: DynamoDBClient | null = null;
const getVarOr = () => (varOr ||= new DynamoDBClient({}));
getVarOr().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "4" } } }));
getVarOr().send(new ScanCommand({ TableName: "Books" }));

// 5. Direct use in function with if (!client) and ??=
let directLet: DynamoDBClient | undefined;
export function readDirect() {
  if (!directLet) {
    directLet = new DynamoDBClient({});
  }
  directLet.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "5" } } }));
  directLet.send(new ScanCommand({ TableName: "Books" }));
}

let directCoalesce: DynamoDBClient | null = null;
export function readDirectCoalesce() {
  directCoalesce ??= new DynamoDBClient({});
  directCoalesce.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "6" } } }));
  directCoalesce.send(new ScanCommand({ TableName: "Books" }));
  (directCoalesce ??= new DynamoDBClient({})).send(
    new GetItemCommand({ TableName: "Books", Key: { id: { S: "7" } } }),
  );
}

// Counter-cases (must stay unresolved)
export let exportedCache: DynamoDBClient | undefined;
function getExported() {
  exportedCache ??= new DynamoDBClient({});
  return exportedCache;
}
getExported().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u1" } } }));

let polluted: { send(cmd: unknown): void } | undefined;
function setPolluted() {
  polluted = flag ? new DynamoDBClient({}) : bus;
  return polluted;
}
setPolluted().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u2" } } }));

let resettable: DynamoDBClient | undefined;
function resetCache() {
  resettable = undefined;
}
void resetCache;
function getResettable() {
  if (resettable) return resettable;
  resettable = new DynamoDBClient({});
  return resettable;
}
getResettable().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u3" } } }));

let unguarded: DynamoDBClient | undefined;
function fillUnguarded() {
  unguarded = new DynamoDBClient({});
}
void fillUnguarded;
unguarded.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u4" } } }));

var dupVar: DynamoDBClient | undefined;
var dupVar: DynamoDBClient | undefined;
function getDupVar() {
  dupVar ??= new DynamoDBClient({});
  return dupVar;
}
getDupVar().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u5" } } }));
