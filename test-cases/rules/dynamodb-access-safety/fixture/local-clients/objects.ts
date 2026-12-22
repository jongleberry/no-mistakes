import { DynamoDBClient, GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient } from "@aws-sdk/lib-dynamodb";

declare const bus: { send(event: unknown): void };
declare const region: string;
declare const other: Record<string, DynamoDBClient>;
declare const expose: (value: unknown) => void;
declare const unknownClient: unknown;
declare const arr: DynamoDBClient[];

// Inline GetItemCommand inputs so client resolution is tested directly.
const raw = new DynamoDBClient({});

// Proven static objects
const clients = {
  east: new DynamoDBClient({}),
  west: DynamoDBDocumentClient.from(raw),
};
clients.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }));
clients["west"].send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
const { east, west: w } = clients;
east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "3" } } }));
w.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "4" } } }));

const frozen = Object.freeze({ east: new DynamoDBClient({}) });
frozen.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "5" } } }));
const asConstObj = { east: new DynamoDBClient({}) } as const;
asConstObj.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "6" } } }));
const satisfiesObj = { east: new DynamoDBClient({}) } satisfies Record<string, DynamoDBClient>;
satisfiesObj.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "7" } } }));

// Mixed object: static client resolves, unrelated bus stays clean, dynamic lookup unresolved
const mixed = { east: new DynamoDBClient({}), bus };
mixed.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "8" } } }));
mixed.bus.send({ event: "ok" });
mixed.bus.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u1" } } }));
mixed[region]?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u2" } } }));

// Homogeneous dynamic lookup with guard / ! / ?.
const byRegion: Record<string, DynamoDBClient> = Object.create(null);
byRegion[region] = new DynamoDBClient({});
const r = byRegion[region];
if (r) r.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "9" } } }));
byRegion[region]!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "10" } } }));
byRegion[region]?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "11" } } }));
void Object.keys(byRegion);
for (const k in byRegion) {
  byRegion[k]?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "12" } } }));
}

// Inline object literal member
({ east: new DynamoDBClient({}) }).east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "13" } } }));

// Failing twin on resolved object client (must report scan)
clients.east.send(new ScanCommand({ TableName: "Books" }));

// Rejected object cases (must stay unresolved)
byRegion[region].send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u3" } } }));
clients.missing.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u4" } } }));
let letObj = { east: new DynamoDBClient({}) };
letObj.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u5" } } }));
const spreadObj = { ...other, east: new DynamoDBClient({}) };
spreadObj.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u6" } } }));
const getterObj = {
  get east() {
    return new DynamoDBClient({});
  },
};
getterObj.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u7" } } }));
const mutatedObj = { east: new DynamoDBClient({}) };
mutatedObj.east = bus as unknown as DynamoDBClient;
mutatedObj.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u8" } } }));
const deletedObj: { east?: DynamoDBClient } = { east: new DynamoDBClient({}) };
delete deletedObj.east;
deletedObj.east?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u9" } } }));
const badDynWrite: Record<string, unknown> = { east: new DynamoDBClient({}) };
badDynWrite[region] = bus;
(badDynWrite.east as DynamoDBClient).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u10" } } }));
const destructWrite = { east: new DynamoDBClient({}) };
({ east: destructWrite.east } = other);
destructWrite.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u11" } } }));
export const exportedObj = { east: new DynamoDBClient({}) };
exportedObj.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u12" } } }));
const escapedObj = { east: new DynamoDBClient({}) };
expose(escapedObj);
escapedObj.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u13" } } }));
const aliasedObj = { east: new DynamoDBClient({}) };
const objAlias = aliasedObj;
objAlias.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u14" } } }));
aliasedObj.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u15" } } }));
const assignedObj = { east: new DynamoDBClient({}) };
Object.assign(assignedObj, other);
assignedObj.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u16" } } }));

// Unrecognized receiver forms (must stay unresolved)
class Holder {
  client: unknown;
  run() {
    (this.client as DynamoDBClient).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u17" } } }));
  }
}
new Holder().run();
arr[0].send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u18" } } }));
(unknownClient as DynamoDBClient).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u19" } } }));

// Unproven object receivers with non-SDK dynamic command must still stay unresolved
declare const dynamicCmd: unknown;
mixed[region]?.send(dynamicCmd);
escapedObj.east.send(dynamicCmd);

// Fix (1) spread and getter unproven cases with dynamicCmd
const baseClients = { east: new DynamoDBClient({}) };
const spreadWithClient = { ...baseClients };
spreadWithClient.east.send(dynamicCmd);
getterObj.east.send(dynamicCmd);

// Fix (2) computed keys overriding earlier non-client properties (const and inline)
const compAfterBus = { bus, [region]: new DynamoDBClient({}) };
compAfterBus.bus.send(dynamicCmd);
const busAfterComp = { [region]: new DynamoDBClient({}), bus };
busAfterComp.bus.send({ event: "ok" });
const compOverClient = { east: new DynamoDBClient({}), [region]: bus };
compOverClient.east.send(dynamicCmd);
({ bus, [region]: new DynamoDBClient({}) }).bus.send(dynamicCmd);
({ [region]: new DynamoDBClient({}), bus }).bus.send({ event: "ok" });
({ east: raw, ...other }).east.send(dynamicCmd);
({ east: raw })[region].send(dynamicCmd);
const inlineCompBus = ({ bus, [region]: new DynamoDBClient({}) }).bus;
inlineCompBus.send(dynamicCmd);

// Fix (3) method calls on client objects
const swappable = {
  east: new DynamoDBClient({}),
  swap() {
    this.east = bus as unknown as DynamoDBClient;
  },
};
swappable.swap();
swappable.east.send(dynamicCmd);
const bracketSwap = {
  east: new DynamoDBClient({}),
  swap() {
    this.east = bus as unknown as DynamoDBClient;
  },
};
bracketSwap["swap"]();
bracketSwap.east.send(dynamicCmd);
const leaking = {
  east: new DynamoDBClient({}),
  leak() {
    expose(this);
  },
};
leaking.leak();
leaking.east.send(dynamicCmd);
const safeMethodObj = {
  east: new DynamoDBClient({}),
  name: "prod",
  label() {
    return this.name;
  },
};
safeMethodObj.label();
safeMethodObj.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "safe-m" } } }));
