import { DynamoDBClient, GetItemCommand } from "@aws-sdk/client-dynamodb";

declare const flag: boolean;
declare const key: string;
declare const bus: { send(event: unknown): void };
declare const dynamicCmd: unknown;

const raw = new DynamoDBClient({});
const clients = { east: raw };
const plain = { ok: 1 };

// Direct inline-object evaluation (eval_members.rs)
({ get east() { return raw; } }).east.send(dynamicCmd);
({ get east() { return bus; } }).east.send({ event: "ok" });
({ get [key]() { return raw; } }).east.send(dynamicCmd);
({ get [key]() { return bus; } }).bus.send({ event: "ok" });
({ east: raw, helper() { return 1; } }).helper();
({ east: raw, ...plain }).east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "i1" } } }));
({ ...plain })[key];
({ ...(flag ? clients : plain) }).east.send(dynamicCmd);
({ ...(flag || clients) }).east.send(dynamicCmd);
({ ...(flag && clients) }).east.send(dynamicCmd);
({ ...({ east: raw }) }).east.send(dynamicCmd);
({ ...raw }).east.send(dynamicCmd);
({ east: raw, helper() { return 1; } })[key].send(dynamicCmd);

// Const-bound inline-object evaluation through ClientIr (resolve_eval.rs)
const irGetterClient = ({ get east() { return raw; } }).east;
const irGetterBus = ({ get east() { return bus; } }).east;
const irCompGetterClient = ({ get [key]() { return raw; } }).east;
const irCompGetterBus = ({ get [key]() { return bus; } }).bus;
const irSpreadClient = ({ ...(flag ? clients : plain) }).east;
const irSpreadPlain = ({ east: raw, ...plain }).east;
const irSpreadInline = ({ ...({ east: raw }) }).east;
const irSpreadAnd = ({ ...(flag && clients) }).east;
const irMethod = ({ east: raw, helper() { return 1; } }).east;
const irDynClient = ({ east: raw, helper() { return 1; } })[key];
const irDynPlain = ({ ok: 1, helper() { return 1; } })[key];
const irCompProp = ({ east: raw, [key]: bus }).east;
const irMethodOverride = ({ east: raw, east() { return 1; } }).east;
irGetterClient.send(dynamicCmd);
irGetterBus.send({ event: "ok" });
irCompGetterClient.send(dynamicCmd);
irCompGetterBus.send({ event: "ok" });
irSpreadClient.send(dynamicCmd);
irSpreadPlain.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "i2" } } }));
irSpreadInline.send(dynamicCmd);
irSpreadAnd.send(dynamicCmd);
irMethod.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "i3" } } }));
irDynClient.send(dynamicCmd);
void irDynPlain;
irCompProp.send(dynamicCmd);
irMethodOverride.send({ event: "ok" });

// Object literals exercising fn_body.rs this-safety visitor and setter/getter/method forms
const thisEdgeObj = {
  east: raw,
  count: 0,
  bump() {
    this.count++;
  },
  drop() {
    delete (this as { east?: DynamoDBClient }).east;
  },
  scanKeys() {
    for (const k in this) void k;
  },
  iterSelf() {
    for (const v of this as unknown as unknown[]) void v;
  },
  callOther() {
    this.bump();
  },
  set eastVal(v: DynamoDBClient) {
    this.east = v;
  },
  get compGetter() {
    return raw;
  },
};
thisEdgeObj.callOther();
thisEdgeObj.east.send(dynamicCmd);
const nonClientThisObj = {
  ok: 1,
  count: 0,
  set val(v: number) {
    this.count = v;
  },
  get [key]() {
    return 1;
  },
};
void nonClientThisObj;

// Sequence expression coverage (ir.rs / eval.rs)
const seqClient = (0, raw);
seqClient.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "i4" } } }));
