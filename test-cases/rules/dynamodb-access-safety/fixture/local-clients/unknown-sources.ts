import { DynamoDBClient, GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";
import * as DdbSdk from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient, paginateQuery } from "@aws-sdk/lib-dynamodb";

type ClientAlias = DynamoDBClient;
type ClientMapAlias = Map<string, ClientAlias>;
type EntryList = Array<[string, DynamoDBClient]>;
type CtxAlias = { db: DynamoDBClient };

declare const rawUntyped: unknown;
declare const entries: Array<[string, DynamoDBClient]>;
declare const readonlyEntries: ReadonlyArray<readonly [string, DynamoDBClient]>;
declare const iterableEntries: Iterable<[string, DynamoDBClient]>;
declare const untypedEntries: Array<[string, unknown]>;
declare const regions: string[];
declare const recClients: Record<string, DynamoDBClient>;
declare const extPool: Map<string, DynamoDBClient>;
declare const extClient: DynamoDBClient;
declare const extClients: DynamoDBClient[];
declare const dynamicCmd: unknown;
declare const flag: boolean;
declare const bus: { send(event: unknown): void };
declare const repo: { get(id: string): unknown; update(id: string): unknown; query(q: string): unknown };
declare function fillClients(m: Map<string, DynamoDBClient>): void;
declare function loadClientEntries(): EntryList;
declare function getOther(x: unknown): unknown;
declare function useTypedClient(c: DynamoDBClient): void;
declare function useTypedPool(m: Map<string, DynamoDBClient>): void;

const raw = new DynamoDBClient({});
const pool = new Map([["east", raw]]);
const clients = { east: raw };

// --- Unknown Maps with TYPE evidence ---
const fromTypedEntries = new Map(entries);
fromTypedEntries.get("east")!.scan({ TableName: "Books" });
fromTypedEntries.get("east")!.query({ TableName: "Books", KeyConditionExpression: "pk = :p", Limit: 1 });
fromTypedEntries.get("east")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "m1" } } }));
fromTypedEntries.get("east")!.send(dynamicCmd);

const fromSpreadTyped = new Map([...readonlyEntries]);
fromSpreadTyped.get("east")!.scan({ TableName: "Books" });
fromSpreadTyped.get("east")!.send(dynamicCmd);

const fromIterable = new Map(iterableEntries);
fromIterable.get("east")!.scan({ TableName: "Books" });

const typeArgMap = new Map<string, DynamoDBClient>(untypedEntries);
typeArgMap.get("east")!.scan({ TableName: "Books" });
typeArgMap.get("east")!.send(dynamicCmd);

const annMap: Map<string, DynamoDBClient> = new Map(untypedEntries);
annMap.get("east")!.scan({ TableName: "Books" });

const castMap = new Map(untypedEntries) as ClientMapAlias;
castMap.get("east")!.scan({ TableName: "Books" });

const typeofMap = new Map<string, typeof raw>(untypedEntries);
typeofMap.get("east")!.scan({ TableName: "Books" });

// --- Unknown Maps with ENTRY evidence ---
const localEntries: Array<[string, unknown]> = [["east", raw]];
const fromLocalEntries = new Map(localEntries);
fromLocalEntries.get("east")!.scan({ TableName: "Books" });
fromLocalEntries.get("east")!.send(dynamicCmd);

const fromSpreadLocal = new Map([...localEntries]);
fromSpreadLocal.get("east")!.scan({ TableName: "Books" });

const fromMapped = new Map(regions.map((r) => [r, new DynamoDBClient({ region: r })]));
fromMapped.get("east")!.scan({ TableName: "Books" });
fromMapped.get("east")!.send(dynamicCmd);

const fromArrayFrom = new Map(Array.from(regions, (r) => [r, new DynamoDBClient({ region: r })]));
fromArrayFrom.get("east")!.scan({ TableName: "Books" });

const fromObjEntriesLocal = new Map(Object.entries(clients));
fromObjEntriesLocal.get("east")!.scan({ TableName: "Books" });

const fromObjEntriesTyped = new Map(Object.entries(recClients));
fromObjEntriesTyped.get("east")!.scan({ TableName: "Books" });

const fromMapEntries = new Map(pool.entries());
fromMapEntries.get("east")!.scan({ TableName: "Books" });

const fromMapSpread = new Map([...pool]);
fromMapSpread.get("east")!.scan({ TableName: "Books" });

const fromEntriesFn = new Map(loadClientEntries());
fromEntriesFn.get("east")!.scan({ TableName: "Books" });

const escapedTyped = new Map<string, DynamoDBClient>();
fillClients(escapedTyped);
escapedTyped.get("east")!.scan({ TableName: "Books" });

extPool.get("east")!.scan({ TableName: "Books" });
extPool.get("east")!.send(dynamicCmd);

useTypedPool(new Map(untypedEntries));

// --- Unknown Maps with "ANOTHER USE" evidence ---
const usedCmdMap = new Map(untypedEntries);
usedCmdMap.get("a")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u" } } }));
usedCmdMap.get("b")!.scan({ TableName: "Books" });
usedCmdMap.get("b")!.send(dynamicCmd);

const usedDocMap = new Map(untypedEntries);
DynamoDBDocumentClient.from(usedDocMap.get("a") as DynamoDBClient);
usedDocMap.get("b")!.scan({ TableName: "Books" });

const usedPaginateMap = new Map(untypedEntries);
void paginateQuery({ client: usedPaginateMap.get("a") as DynamoDBClient }, { TableName: "Books" });
usedPaginateMap.get("b")!.scan({ TableName: "Books" });

const usedInstanceofMap = new Map(untypedEntries);
if (usedInstanceofMap.get("a") instanceof DynamoDBClient) {
  usedInstanceofMap.get("b")!.scan({ TableName: "Books" });
}

const usedForOfMap = new Map(untypedEntries);
for (const [, c] of usedForOfMap) {
  useTypedClient(c as DynamoDBClient);
}
usedForOfMap.get("b")!.scan({ TableName: "Books" });

// --- Pass-through factories ---
const passThrough = (c: unknown) => c;
passThrough(raw).scan({ TableName: "Books" });
passThrough(raw).query({ TableName: "Books", KeyConditionExpression: "pk = :p", Limit: 1 });
passThrough(raw).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "p1" } } }));
passThrough(raw).send(dynamicCmd);
passThrough(pool.get("east")).scan({ TableName: "Books" });
passThrough(fromTypedEntries.get("east")).send(dynamicCmd);
passThrough(extClient).scan({ TableName: "Books" });
passThrough(rawUntyped as DynamoDBClient).scan({ TableName: "Books" });

// Clean twins on the SAME pass-through factory
passThrough(repo).get("id-1");
passThrough(repo).update("id-1");
passThrough(repo).query("pk-1");
passThrough(bus).send({ event: "ok" });

// Pass-through variants
const pickSecond = (_k: string, c: unknown) => c;
pickSecond("k", raw).scan({ TableName: "Books" });
pickSecond("k", repo).get("id-2");

const pickCond = (a: unknown, b: unknown) => (flag ? a : b);
pickCond(repo, raw).scan({ TableName: "Books" });
pickCond(repo, bus).send({ event: "ok" });

const pickCoalesce = (a: unknown, b: unknown) => a ?? b;
pickCoalesce(raw, repo).scan({ TableName: "Books" });

const withDefault = (c: unknown = raw) => c;
withDefault(repo).scan({ TableName: "Books" });

const withTemp = (c: unknown) => {
  const x = c;
  return x;
};
withTemp(raw).scan({ TableName: "Books" });
withTemp(repo).get("id-3");

const chainedPt = (c: unknown) => passThrough(c);
chainedPt(raw).scan({ TableName: "Books" });
chainedPt(repo).get("id-4");

const ptAlias = passThrough;
ptAlias(raw).scan({ TableName: "Books" });
ptAlias(repo).get("id-5");

const asyncPt = async (c: unknown) => c;
void (async () => (await asyncPt(raw)).scan({ TableName: "Books" }));

const typedParamPt = (c: DynamoDBClient) => c;
typedParamPt(rawUntyped).scan({ TableName: "Books" });

const typedRetPt = (x: unknown): DynamoDBClient => x as DynamoDBClient;
typedRetPt(rawUntyped).scan({ TableName: "Books" });

const destructuredPt = ({ db }: { db: DynamoDBClient }) => db;
destructuredPt({ db: raw }).scan({ TableName: "Books" });

const restPt = (...args: unknown[]) => args[0];
restPt(raw).scan({ TableName: "Books" });
restPt(...extClients).scan({ TableName: "Books" });
restPt(repo).get("id-6");

// Unevidenced / unrecognized forms stay quiet
const opaque = (x: unknown) => getOther(x);
opaque(raw).get("id-7");
void new ScanCommand({ TableName: "Books" });

// Additional entry/type/propagation coverage cases
declare function getRec(): Record<string, DynamoDBClient>;
declare function getAny(): any;
declare const idxRec: { [k: string]: DynamoDBClient };
declare const tupClients: [DynamoDBClient];

const fromBlockMap = new Map(regions.map((r) => { return [r, new DynamoDBClient({ region: r })]; }));
fromBlockMap.get("east")!.scan({ TableName: "Books" });
const pushed: Array<[string, unknown]> = [];
pushed.push(["east", raw]);
const fromPushed = new Map(pushed);
fromPushed.get("east")!.scan({ TableName: "Books" });
function buildEntries() { return [["east", raw]]; }
const fromLocalEntriesFn = new Map(buildEntries() as Array<[string, unknown]>);
fromLocalEntriesFn.get("east")!.scan({ TableName: "Books" });
const fromInlineObjEntries = new Map(Object.entries({ east: raw }));
fromInlineObjEntries.get("east")!.scan({ TableName: "Books" });
const fromCallObjEntries = new Map(Object.entries(getRec()));
fromCallObjEntries.get("east")!.scan({ TableName: "Books" });
const fromIdxRec = new Map(Object.entries(idxRec));
fromIdxRec.get("east")!.scan({ TableName: "Books" });
const fromCastEntries = new Map(untypedEntries as Array<[string, DynamoDBClient]>);
fromCastEntries.get("east")!.scan({ TableName: "Books" });
const fromCondEntries = new Map(flag ? entries : untypedEntries);
fromCondEntries.get("east")!.scan({ TableName: "Books" });
const fromPtEntries = new Map(passThrough(entries) as Array<[string, unknown]>);
fromPtEntries.get("east")!.scan({ TableName: "Books" });
const nsMap = new Map<string, DdbSdk.DynamoDBClient>(untypedEntries);
nsMap.get("east")!.scan({ TableName: "Books" });
const unionMap = new Map<string, Readonly<DynamoDBClient> | undefined>(untypedEntries);
unionMap.get("east")!.scan({ TableName: "Books" });
const interMap = new Map<string, DynamoDBClient & { tag?: string }>(untypedEntries);
interMap.get("east")!.scan({ TableName: "Books" });
const typeofExtMap = new Map<string, typeof extClient>(untypedEntries);
typeofExtMap.get("east")!.scan({ TableName: "Books" });
const destructAliasPt = ({ db }: CtxAlias) => db;
destructAliasPt({ db: raw }).scan({ TableName: "Books" });
restPt(...tupClients).scan({ TableName: "Books" });

const mapAlias = usedCmdMap.get("a")!;
mapAlias.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "ma" } } }));
const evPassArg: any = getAny();
passThrough(evPassArg).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "ep1" } } }));
passThrough(evPassArg).scan({ TableName: "Books" });
const evPassArg2: any = getAny();
const evVar = passThrough(evPassArg2);
evVar.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "ep2" } } }));
passThrough(evPassArg2).scan({ TableName: "Books" });
function unknownClientFn() { return getOther(null); }
unknownClientFn().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "uf1" } } }));
unknownClientFn().scan({ TableName: "Books" });
passThrough(unknownClientFn()).scan({ TableName: "Books" });
const fromPtVar = passThrough(raw);
fromPtVar.scan({ TableName: "Books" });
const typedVar: DynamoDBClient = getAny();
typedVar.scan({ TableName: "Books" });
const { db: destructDb }: { db: DynamoDBClient } = getAny();
destructDb.scan({ TableName: "Books" });
(rawUntyped satisfies DynamoDBClient).scan({ TableName: "Books" });
export function localTypedVarFn() {
  const localTyped: DynamoDBClient = getAny();
  localTyped.scan({ TableName: "Books" });
}

// Additional realistic coverage twins
const fromFnExprMap = new Map(regions.map(function (r) { return [r, new DynamoDBClient({ region: r })]; }));
fromFnExprMap.get("east")!.scan({ TableName: "Books" });
const fromArrayFromSrc = new Map(Array.from(entries));
fromArrayFromSrc.get("east")!.scan({ TableName: "Books" });
const fromTupleCast = new Map(untypedEntries as [[string, DynamoDBClient]]);
fromTupleCast.get("east")!.scan({ TableName: "Books" });
const fromUnionPairCast = new Map(untypedEntries as Array<[string, DynamoDBClient] | [string, string]>);
fromUnionPairCast.get("east")!.scan({ TableName: "Books" });
const usedValuesMap = new Map(untypedEntries);
for (const v of usedValuesMap.values()) {
  useTypedClient(v as DynamoDBClient);
}
usedValuesMap.get("b")!.scan({ TableName: "Books" });
const usedNsCmdMap = new Map(untypedEntries);
usedNsCmdMap.get("a")?.send(new DdbSdk.GetItemCommand({ TableName: "Books", Key: { id: { S: "ns" } } }));
usedNsCmdMap.get("b")!.scan({ TableName: "Books" });
(<DynamoDBClient>rawUntyped).scan({ TableName: "Books" });
const restTypedPt = (...args: DynamoDBClient[]) => args[0];
restTypedPt(rawUntyped as DynamoDBClient).scan({ TableName: "Books" });
const retTypedLocal = (x: unknown) => {
  const c: DynamoDBClient = x as DynamoDBClient;
  return c;
};
retTypedLocal(rawUntyped).scan({ TableName: "Books" });
const makeFromSpread = () => restPt(...extClients);
makeFromSpread().scan({ TableName: "Books" });
const makeFromPtEv = () => passThrough(evPassArg2);
makeFromPtEv().scan({ TableName: "Books" });
const retRestArr = (...args: DynamoDBClient[]) => args;
void retRestArr;
const typeofNonClientMap = new Map<string, typeof repo>(untypedEntries);
typeofNonClientMap.get("a")?.get("id");

// Reported twins: typeof naming a real client, and Object.entries with non-client typeof cast
const nonClientDefaults = { id: "d1", name: "default" };
declare const anyEntries: Array<[string, any]>;

const typeofCastClientMap = new Map(untypedEntries);
const _castClient = typeofCastClientMap.get("a") as typeof raw;
void _castClient;
typeofCastClientMap.get("b")!.scan({ TableName: "Books" });

const typeofAnnClientMap = new Map(anyEntries);
const _annClient: typeof raw | undefined = typeofAnnClientMap.get("a");
void _annClient;
typeofAnnClientMap.get("b")!.scan({ TableName: "Books" });

const typeofObjEntriesRealClients = new Map(
  Object.entries(clients as unknown as Record<string, typeof nonClientDefaults>),
);
typeofObjEntriesRealClients.get("east")!.scan({ TableName: "Books" });
