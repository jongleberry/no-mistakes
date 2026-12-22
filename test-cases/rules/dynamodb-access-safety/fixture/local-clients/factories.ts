import { DynamoDBClient, GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient, QueryCommand } from "@aws-sdk/lib-dynamodb";

declare const bus: { send(event: unknown): void };
declare const dynamicCmd: unknown;
declare const flag: boolean;
declare const fallback: { send(cmd: unknown): void };

// Inline GetItemCommand inputs so client resolution is tested directly.

// Proven same-file factories
const makeExpr = () => new DynamoDBClient({});
const makeBlock = () => {
  const raw = new DynamoDBClient({});
  return DynamoDBDocumentClient.from(raw);
};
function makeDecl() {
  return new DynamoDBClient({});
}
const makeFnExpr = function () {
  return new DynamoDBClient({});
};
const makeChained = () => DynamoDBDocumentClient.from(makeExpr());
const sharedRaw = new DynamoDBClient({});
const getShared = () => sharedRaw;
const makeAlias = makeExpr;
const pool = new Map([["east", new DynamoDBClient({})]]);
const makeFromMap = () => pool.get("east")!;
const clients = { east: new DynamoDBClient({}) };
const makeFromObj = () => clients.east;

// Proven factory calls (clean keyed GetItem / limited Query)
makeExpr().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }));
makeBlock().send(new QueryCommand({ TableName: "Books", KeyConditionExpression: "pk = :p", Limit: 1 }));
makeBlock().query({ TableName: "Books", KeyConditionExpression: "pk = :p", Limit: 1 });
makeDecl().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
makeFnExpr().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "3" } } }));
makeChained().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "4" } } }));
getShared().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "5" } } }));
makeAlias().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "6" } } }));
makeFromMap().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "7" } } }));
makeFromObj().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "8" } } }));
hoistedFactory().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "9" } } }));

function hoistedFactory() {
  return new DynamoDBClient({});
}

// Failing twins on proven factories (must report scan / unresolved command)
makeExpr().send(new ScanCommand({ TableName: "Books" }));
makeBlock().scan({ TableName: "Books" });
makeExpr().send(dynamicCmd);

// Rejected factories (must stay unresolved, never treated as unrelated)
const asyncArrow = async () => new DynamoDBClient({});
async function asyncDecl() {
  return new DynamoDBClient({});
}
function* genFactory() {
  yield new DynamoDBClient({});
  return new DynamoDBClient({});
}
const condTernary = () => (flag ? new DynamoDBClient({}) : new DynamoDBClient({}));
const condIfElse = () => {
  if (flag) {
    return new DynamoDBClient({});
  } else {
    return new DynamoDBClient({});
  }
};
const condFallthrough = () => {
  if (flag) return new DynamoDBClient({});
  return sharedRaw;
};
const condSwitch = (kind: string) => {
  switch (kind) {
    default:
      return new DynamoDBClient({});
  }
};
const tryFactory = () => {
  try {
    return new DynamoDBClient({});
  } catch {
    return new DynamoDBClient({});
  }
};
const logicalReturn = () => pool.get("east") ?? new DynamoDBClient({});
const unguardedMapReturn = () => pool.get("east");
function directRec(): DynamoDBClient {
  return directRec();
}
function ping(): DynamoDBClient {
  return pong();
}
function pong(): DynamoDBClient {
  return ping();
}
let reassignedMake = () => new DynamoDBClient({});
reassignedMake = () => new DynamoDBClient({});
function reassignedDecl() {
  return new DynamoDBClient({});
}
(reassignedDecl as unknown) = () => new DynamoDBClient({});
const partialUnknown = () => (flag ? new DynamoDBClient({}) : fallback);
const missingReturn = () => {
  new DynamoDBClient({});
};
const passThrough = (c: unknown) => c;

asyncArrow().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u1" } } }));
asyncDecl().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u2" } } }));
genFactory().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u3" } } }));
condTernary().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u4" } } }));
condIfElse().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u5" } } }));
condFallthrough().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u6" } } }));
condSwitch("a").send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u7" } } }));
tryFactory().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u8" } } }));
logicalReturn().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u9" } } }));
unguardedMapReturn().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u10" } } }));
directRec().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u11" } } }));
ping().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u12" } } }));
reassignedMake().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u13" } } }));
reassignedDecl().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u14" } } }));
partialUnknown().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u15" } } }));
missingReturn().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u16" } } }));
passThrough(sharedRaw).send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u17" } } }));

// Shadowed factory and shadowed DynamoDBClient (unrelated, must stay clean)
function shadowed(makeExpr: () => { send(x: unknown): void }) {
  class DynamoDBClient {
    send(_x: unknown) {}
  }
  const fake = () => new DynamoDBClient();
  fake().send({ event: "ok" });
  makeExpr().send({ event: "ok" });
}
shadowed(() => bus);

// Unrelated non-DynamoDB factory (must stay clean)
const getBus = () => bus;
getBus().send({ event: "created" });

// Re-declared var factory (must stay unresolved)
var varFactory = () => new DynamoDBClient({});
var varFactory = () => new DynamoDBClient({});
varFactory().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u18" } } }));

// Unproven receivers with non-SDK dynamic command must still stay unresolved
async function dynamicOnUnproven() {
  (await asyncDecl()).send(dynamicCmd);
  condTernary().send(dynamicCmd);
  reassignedMake().send(dynamicCmd);
}
void dynamicOnUnproven();

// Additional unproven value-flow cases with dynamicCmd
function condAssignFactory() {
  let c;
  if (flag) c = new DynamoDBClient({});
  return c;
}
let flipFactory: () => { send(cmd: unknown): void } = () => bus;
flipFactory = () => new DynamoDBClient({});
const pingRec = (): { send(cmd: unknown): void } => (flag ? new DynamoDBClient({}) : pongRec());
const pongRec = (): { send(cmd: unknown): void } => pingRec();
condAssignFactory()!.send(dynamicCmd);
flipFactory().send(dynamicCmd);
pongRec().send(dynamicCmd);
