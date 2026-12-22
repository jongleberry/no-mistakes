import { DynamoDBClient, GetItemCommand } from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient } from "@aws-sdk/lib-dynamodb";

declare const flag: boolean;
declare const key: string;
declare const other: Record<string, DynamoDBClient>;
declare const bus: { send(event: unknown): void };

const raw = new DynamoDBClient({});
const pool = new Map([["east", new DynamoDBClient({})]]);
const clients = { east: new DynamoDBClient({}) };

// Constant expressions covering coalesce, conditional, and, inline object, and optional from
const coalesceClient = pool.get("east") ?? raw;
const condClient = flag ? raw : pool.get("east")!;
const andClient = flag && raw;
const inlineObjClient = ({ east: new DynamoDBClient({}) }).east;
const inlineObjSpread = ({ ...other, east: new DynamoDBClient({}) }).east;
const optFrom = DynamoDBDocumentClient?.from(raw);
const getCoalesce = () => coalesceClient;
const getCond = () => condClient;
const getAnd = () => andClient;
const getInline = () => inlineObjClient;
const getOptFrom = () => optFrom;

getCoalesce().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }));
getCond().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
getAnd().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "3" } } }));
getInline().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "4" } } }));
getOptFrom().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "5" } } }));
inlineObjSpread.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "6" } } }));

// Runtime conditional, logical, destructuring default, and compound assignments
const { east: defaulted = raw } = clients;
defaulted.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "7" } } }));
const dynCond = flag ? raw : pool.get("east");
dynCond.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "8" } } }));
const a = pool.get("east");
(a ? a : raw).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "9" } } }));
(flag && raw).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "10" } } }));
let nullishAssign = pool.get("east");
nullishAssign ??= raw;
nullishAssign.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "11" } } }));
let andAssign = pool.get("east");
andAssign &&= raw;
andAssign.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "12" } } }));
const optionalProp = clients?.east;
optionalProp.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "13" } } }));

// Reversed guards
if (undefined !== a) a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "14" } } }));
if ("undefined" !== typeof a) {
  a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "15" } } }));
}
if (null != a) a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "16" } } }));
if (undefined === a) {
  a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "17" } } }));
} else {
  a.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "18" } } }));
}

// Export forms, computed key, computed delete, and async/await inside const
const exportedByName = new Map([["east", raw]]);
export { exportedByName };
const defaultExportObj = { east: raw };
export default defaultExportObj;
export const exportedFactory = () => new DynamoDBClient({});
exportedFactory().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "19" } } }));

const computedObj = { [key]: new DynamoDBClient({}) };
computedObj[key]?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "20" } } }));
const dynDelObj: Record<string, DynamoDBClient> = { east: raw };
delete dynDelObj[key];
dynDelObj.east?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "21" } } }));
const badSpreadMap = new Map([["east", raw], ...[]]);
badSpreadMap.get("east")?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "22" } } }));
const nonClientMut = { east: raw, bus };
nonClientMut.bus = bus;
nonClientMut.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "23" } } }));
export async function awaitedConst() {
  const awaitedClient = await Promise.resolve(raw);
  awaitedClient.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "24" } } }));
  awaitedClient.send(dynamicCmd);
}
const asyncMap = new Map([["east", raw]]);
async function getAsyncClient() {
  return await asyncMap.get("east");
}
void getAsyncClient;
declare const dynamicCmd: unknown;
