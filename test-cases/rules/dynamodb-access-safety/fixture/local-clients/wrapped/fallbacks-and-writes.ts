import { DynamoDBClient, GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

declare const wrappedDynamo: { send(cmd: unknown): unknown };
declare const wrappedDynamoB: { send(cmd: unknown): unknown };
declare const dynamicCmd: unknown;
declare const region: string;
declare const bus: { send(event: unknown): void };

const raw = new DynamoDBClient({});
const rawPool = new Map([["east", raw]]);
const wrappedPool = new Map([["east", wrappedDynamo]]);

// 1. Wrapper fallbacks with ?? and ||
const fbNullish = rawPool.get("east") ?? wrappedDynamo;
fbNullish.scan({ TableName: "Books" });
fbNullish.query({ TableName: "Books", KeyConditionExpression: "pk = :p", Limit: 1 });
fbNullish.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "fb1" } } }));
fbNullish.send(dynamicCmd);

const fbOr = rawPool.get("east") || wrappedDynamo;
fbOr.scan({ TableName: "Books" });
fbOr.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "fb2" } } }));
fbOr.send(dynamicCmd);

const fbWrapRaw = wrappedPool.get("east") ?? raw;
fbWrapRaw.scan({ TableName: "Books" });
fbWrapRaw.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "fb3" } } }));
fbWrapRaw.send(dynamicCmd);

const fbDiffWrap = wrappedPool.get("east") ?? wrappedDynamoB;
fbDiffWrap.scan({ TableName: "Books" });
fbDiffWrap.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "fb4" } } }));
fbDiffWrap.send(dynamicCmd);

// Clean twin: both sides share the exact same wrapper
const fbSameWrap = wrappedPool.get("east") ?? wrappedDynamo;
fbSameWrap.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "fb-same" } } }));

// 2. Local variable ??= and ||= keep the old value as a possibility
let assignNullish = rawPool.get("east");
assignNullish ??= wrappedDynamo;
assignNullish.scan({ TableName: "Books" });
assignNullish.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "an1" } } }));

let assignOr = rawPool.get("east");
assignOr ||= wrappedDynamo;
assignOr.scan({ TableName: "Books" });
assignOr.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "ao1" } } }));

let assignRawOld = raw;
assignRawOld ??= wrappedDynamo;
assignRawOld.scan({ TableName: "Books" });
assignRawOld.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "ar1" } } }));

let assignSame = wrappedPool.get("east");
assignSame ??= wrappedDynamo;
assignSame.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "as1" } } }));

let assignWrapOld = wrappedDynamo;
assignWrapOld ??= raw;
assignWrapOld.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "aw1" } } }));

// Destructuring default fallback
const dynRawObj: Record<string, DynamoDBClient> = Object.create(null);
dynRawObj[region] = raw;
const { east: defaulted = wrappedDynamo } = dynRawObj;
defaulted.scan({ TableName: "Books" });
defaulted.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "def1" } } }));

// 3. Property replacement (=) drops stale wrapper provenance
const repWrapToRaw = { east: wrappedDynamo };
repWrapToRaw.east = raw;
repWrapToRaw.east.scan({ TableName: "Books" });
repWrapToRaw.east.query({ TableName: "Books", KeyConditionExpression: "pk = :p", Limit: 1 });
repWrapToRaw.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "r1" } } }));
repWrapToRaw.east.send(dynamicCmd);

const repRawToWrap = { east: raw };
repRawToWrap.east = wrappedDynamo;
repRawToWrap.east.scan({ TableName: "Books" });
repRawToWrap.east.query({ TableName: "Books", KeyConditionExpression: "pk = :p", Limit: 1 });
repRawToWrap.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "r2" } } }));
repRawToWrap.east.send(dynamicCmd);

const repDiffWrap = { east: wrappedDynamo };
repDiffWrap.east = wrappedDynamoB;
repDiffWrap.east.scan({ TableName: "Books" });
repDiffWrap.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "r3" } } }));
repDiffWrap.east.send(dynamicCmd);

// Clean twin: same wrapper replacement preserves provenance
const repSameWrap = { east: wrappedDynamo };
repSameWrap.east = wrappedDynamo;
repSameWrap.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "r-same" } } }));

// 4. Property ??= and ||= preserve existing value as a possibility
const propNullishRaw = { east: raw };
propNullishRaw.east ??= wrappedDynamo;
propNullishRaw.east.scan({ TableName: "Books" });
propNullishRaw.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "pn1" } } }));

const propOrRaw = { east: raw };
propOrRaw.east ||= wrappedDynamo;
propOrRaw.east.scan({ TableName: "Books" });
propOrRaw.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "po1" } } }));

const propNullishWrap = { east: wrappedDynamo };
propNullishWrap.east ??= raw;
propNullishWrap.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "pw1" } } }));

const propMaybeWrapToRaw: Record<string, unknown> = {};
propMaybeWrapToRaw.east = wrappedDynamo;
propMaybeWrapToRaw.east ??= raw;
propMaybeWrapToRaw.east?.scan({ TableName: "Books" });
propMaybeWrapToRaw.east?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "pm1" } } }));

const propMaybeRawToWrap: Record<string, unknown> = {};
propMaybeRawToWrap.east = raw;
propMaybeRawToWrap.east ||= wrappedDynamo;
propMaybeRawToWrap.east?.scan({ TableName: "Books" });
propMaybeRawToWrap.east?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "pm2" } } }));

const propMaybeSame: Record<string, unknown> = {};
propMaybeSame.east = wrappedDynamo;
propMaybeSame.east ??= wrappedDynamo;
propMaybeSame.east?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "pm-same" } } }));

// 5. Dynamic write and computed key over wrapper property, plus non-client -> client write
const dynOverWrap: Record<string, unknown> = { east: wrappedDynamo };
dynOverWrap[region] = raw;
dynOverWrap.east.scan({ TableName: "Books" });
dynOverWrap.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "dw1" } } }));

const compOverWrap = { east: wrappedDynamo, [region]: raw };
compOverWrap.east.scan({ TableName: "Books" });
compOverWrap.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "cw1" } } }));

const nonClientToClient: { east: unknown } = { east: bus };
nonClientToClient.east = raw;
nonClientToClient.east.send(dynamicCmd);
nonClientToClient.east.send(new ScanCommand({ TableName: "Books" }));

// Type query referencing a configured customWrapper
declare const untypedEntries: Array<[string, unknown]>;
const typeofWrapMap = new Map<string, typeof wrappedDynamo>(untypedEntries);
typeofWrapMap.get("east")!.scan({ TableName: "Books" });

// 6. null / undefined placeholders preserve MaybeClient and wrapper provenance
const phNullAssign: { east: DynamoDBClient | null } = { east: null };
phNullAssign.east = raw;
phNullAssign.east!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "phn1" } } }));
phNullAssign.east!.scan({ TableName: "Books" });
phNullAssign.east.scan({ TableName: "Books" });

const phNullCoalesce: { east: DynamoDBClient | null } = { east: null };
phNullCoalesce.east ??= raw;
phNullCoalesce.east!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "phn2" } } }));
phNullCoalesce.east?.scan({ TableName: "Books" });

const phUndefAssign: { east: DynamoDBClient | undefined } = { east: undefined };
phUndefAssign.east = raw;
phUndefAssign.east!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "phu1" } } }));
phUndefAssign.east!.scan({ TableName: "Books" });

const phUndefCoalesce: { east: DynamoDBClient | undefined } = { east: undefined };
phUndefCoalesce.east ??= raw;
phUndefCoalesce.east!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "phu2" } } }));
phUndefCoalesce.east?.scan({ TableName: "Books" });

const phCastAssign = { east: null as DynamoDBClient | null };
phCastAssign.east = raw;
phCastAssign.east!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "phc1" } } }));
phCastAssign.east!.scan({ TableName: "Books" });

const phCastCoalesce = { east: null as DynamoDBClient | null };
phCastCoalesce.east ??= raw;
phCastCoalesce.east!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "phc2" } } }));
phCastCoalesce.east?.scan({ TableName: "Books" });

const phWrapNullAssign: { east: typeof wrappedDynamo | null } = { east: null };
phWrapNullAssign.east = wrappedDynamo;
phWrapNullAssign.east!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "phwn1" } } }));

const phWrapNullCoalesce: { east: typeof wrappedDynamo | null } = { east: null };
phWrapNullCoalesce.east ??= wrappedDynamo;
phWrapNullCoalesce.east!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "phwn2" } } }));

const phWrapUndefAssign: { east: typeof wrappedDynamo | undefined } = { east: undefined };
phWrapUndefAssign.east = wrappedDynamo;
phWrapUndefAssign.east!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "phwu1" } } }));

const phWrapUndefCoalesce: { east: typeof wrappedDynamo | undefined } = { east: undefined };
phWrapUndefCoalesce.east ??= wrappedDynamo;
phWrapUndefCoalesce.east!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "phwu2" } } }));

const phWrapCastCoalesce = { east: null as typeof wrappedDynamo | null };
phWrapCastCoalesce.east ??= wrappedDynamo;
phWrapCastCoalesce.east!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "phwc1" } } }));

const phBusThenRaw: { east: unknown } = { east: null };
phBusThenRaw.east = bus;
phBusThenRaw.east = raw;
phBusThenRaw.east.send(dynamicCmd);
