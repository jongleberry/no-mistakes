const { DynamoDBClient, GetItemCommand } = require("@aws-sdk/client-dynamodb");

const raw = new DynamoDBClient({});

// Plain JS local entries array
const localEntries = [["east", raw]];
const fromLocal = new Map(localEntries);
fromLocal.get("east").scan({ TableName: "Books" });

// Plain JS "another use" evidence on an unknown Map
function inspectUnknown(unknownEntries, dynamicCmd) {
  const pool = new Map(unknownEntries);
  pool.get("a").send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "js1" } } }));
  pool.get("b").scan({ TableName: "Books" });
  pool.get("b").send(dynamicCmd);
}

// Plain JS pass-through with evidenced unknown arg and clean twin
const passThrough = (c) => c;
function runPassThrough(unknownClient, repo, dynamicCmd) {
  unknownClient.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "js2" } } }));
  passThrough(unknownClient).scan({ TableName: "Books" });
  passThrough(unknownClient).send(dynamicCmd);
  passThrough(repo).get("id-1");
  passThrough(repo).update("id-1");
}

module.exports = { inspectUnknown, runPassThrough };
