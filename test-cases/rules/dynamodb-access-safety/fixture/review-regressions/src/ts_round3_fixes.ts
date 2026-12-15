import {
  BatchGetItemCommand,
  DynamoDB,
  DynamoDBClient,
  QueryCommand,
  ScanCommand,
  TransactWriteItemsCommand,
} from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function spreadOverridesScalar(overrides: Record<string, unknown>) {
  return client.send(
    new QueryCommand({
      TableName: "orders",
      IndexName: "by-customer",
      ConsistentRead: true,
      ...overrides,
    }),
  );
}

const staticGsiBase = {
  TableName: "orders",
  IndexName: "by-customer",
};

export async function spreadResolvedConst() {
  return client.send(
    new QueryCommand({
      ...staticGsiBase,
      ConsistentRead: true,
    }),
  );
}

export async function fieldsAfterSpreadPreserved(overrides: Record<string, unknown>) {
  return client.send(
    new QueryCommand({
      ...overrides,
      TableName: "orders",
      IndexName: "by-customer",
      ConsistentRead: true,
      KeyConditionExpression: "customerId = :c",
    }),
  );
}

export async function dynamicConsistentReadResetsEarlierLiteral(flag: boolean) {
  return client.send(
    new QueryCommand({
      TableName: "orders",
      IndexName: "by-customer",
      ConsistentRead: true,
      ConsistentRead: flag as never,
      KeyConditionExpression: "customerId = :c",
    }),
  );
}

export async function txPutAndUpdateSamePk(dynName: string) {
  await client.send(
    new TransactWriteItemsCommand({
      TransactItems: [
        {
          Put: {
            TableName: "orders",
            Item: { pk: { S: "TX#1" }, sk: { S: "V1" }, name: { S: "Alice" } },
          },
        },
        { Update: { TableName: "orders", Key: { pk: { S: "TX#1" }, sk: { S: "V1" } } } },
      ],
    }),
  );

  await client.send(
    new TransactWriteItemsCommand({
      TransactItems: [
        { Put: { TableName: "undeclared_tbl", Item: { pk: { S: "TX#1" } } } },
        { Put: { TableName: "undeclared_tbl", Item: { pk: { S: "TX#1" } } } },
      ],
    }),
  );

  await client.send(
    new TransactWriteItemsCommand({
      TransactItems: [
        {
          Put: {
            TableName: "orders",
            Item: { pk: { S: "TX#2" }, sk: { S: "V1" }, name: { S: dynName } },
          },
        },
        { Delete: { TableName: "orders", Key: { pk: { S: "TX#2" }, sk: { S: "V1" } } } },
      ],
    }),
  );
}

export function scopedClientHost() {
  const localClient = new DynamoDB({});
  return localClient.query({ TableName: "orders", Limit: 1 });
}

export function unrelatedClientParam(localClient: { scan: (arg: unknown) => unknown }) {
  return localClient.scan({ TableName: "orders" });
}

export function shadowedClientVar(flag: boolean) {
  const c = new DynamoDB({});
  if (flag) {
    const c = { scan: (_: unknown) => {} };
    c.scan({ TableName: "orders" });
  }
  return c.query({ TableName: "orders", Limit: 1 });
}

const topClient = new DynamoDB({});

export function innerShadowTopClient() {
  const topClient = { scan: (_: unknown) => {} };
  return topClient.scan({ TableName: "orders" });
}

export async function blockCommandReassignments() {
  let cmd: unknown = new ScanCommand({ TableName: "orders" });
  {
    cmd = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :p", Limit: 1 });
  }
  await client.send(cmd as never);

  let cmd2: unknown = new QueryCommand({ TableName: "orders", Limit: 1 });
  {
    cmd2 = new ScanCommand({ TableName: "orders" });
  }
  await client.send(cmd2 as never);

  const outerCmd = new ScanCommand({ TableName: "orders" });
  {
    const outerCmd = new QueryCommand({ TableName: "orders", Limit: 1 });
    await client.send(outerCmd);
  }
  await client.send(outerCmd);
  void topClient;
}

export async function forLoopCommandScoping(keepGoing: () => boolean, items: string[]) {
  let cmd: unknown = new QueryCommand({ TableName: "orders", Limit: 1 });
  for (cmd = new ScanCommand({ TableName: "orders" }); keepGoing();) {
    await Promise.resolve();
  }
  await client.send(cmd as never);

  const outerScan = new ScanCommand({ TableName: "orders" });
  for (const outerScan of items) {
    void outerScan;
  }
  await client.send(outerScan);
}

export async function nestedScanInInput() {
  await client.send(
    new QueryCommand({
      TableName: await (async () => {
        await client.send(new ScanCommand({ TableName: "orders" }));
        return "orders";
      })(),
      KeyConditionExpression: "pk = :p",
      Limit: 1,
    }),
  );
}

export async function uncalledHelperReassignsOuterCommand() {
  let cmd: unknown = new ScanCommand({ TableName: "orders" });
  function neverCalled() {
    cmd = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :p", Limit: 1 });
  }
  void neverCalled;
  await client.send(cmd as never);
}

export async function mutatedDefaultsObjectClearsStaleFields() {
  const defaults: { TableName: string; ConsistentRead?: boolean; IndexName?: string } = {
    TableName: "orders",
    IndexName: "by-customer",
    ConsistentRead: true,
  };
  defaults.ConsistentRead = false;
  await client.send(
    new QueryCommand({
      ...defaults,
      KeyConditionExpression: "customerId = :c",
      Limit: 1,
    }),
  );
}

export async function unknownIndexSpreadBeforeTableAndKeyCond(opts: Record<string, unknown>) {
  return client.send(
    new QueryCommand({
      ...opts,
      TableName: "orders",
      KeyConditionExpression: "customerId = :c",
      Limit: 1,
    }),
  );
}

export async function branchReassignsDifferentScanInputs(flag: boolean) {
  let cmd = new ScanCommand({ TableName: "orders", Limit: 10 });
  if (flag) {
    cmd = new ScanCommand({ TableName: "orders", Limit: 1 });
  }
  await client.send(cmd);
}

export async function batchGetSpreadBeforeKeys(readOpts: Record<string, unknown>) {
  return client.send(
    new BatchGetItemCommand({
      RequestItems: {
        orders: {
          ...readOpts,
          Keys: [{ pk: { S: "1" } }, { pk: { S: "2" } }],
        },
      },
    }),
  );
}

export async function joinedSingleItemQueryPreservesLimit(flag: boolean) {
  let cmd = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p1",
    Limit: 1,
  });
  if (flag) {
    cmd = new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :p2",
      Limit: 1,
    });
  }
  const res = await client.send(cmd);
  return res.Items?.[0];
}

export async function nestedExprAttrWritePreservesLimit(pk: string) {
  const input = {
    TableName: "orders",
    KeyConditionExpression: "pk = :pk",
    ExpressionAttributeValues: { ":pk": { S: "initial" } },
    Limit: 1,
  };
  input.ExpressionAttributeValues[":pk"] = { S: pk };
  const res = await client.send(new QueryCommand(input));
  return res.Items?.[0];
}

export async function iifeReplacesScanWithQuery() {
  let cmd: unknown = new ScanCommand({ TableName: "orders" });
  (() => {
    cmd = new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :p",
      Limit: 1,
    });
  })();
  await client.send(cmd as never);
}

export async function joinedAliasedKeyConditionPreservesNames(flag: boolean) {
  let cmd = new QueryCommand({
    TableName: "orders",
    IndexName: "by-customer",
    KeyConditionExpression: "#customer = :id",
    ExpressionAttributeNames: { "#customer": "customerId" },
    ExpressionAttributeValues: { ":id": { S: "c1" } },
    Limit: 1,
  });
  if (flag) {
    cmd = new QueryCommand({
      TableName: "orders",
      IndexName: "by-customer",
      KeyConditionExpression: "#customer = :id",
      ExpressionAttributeNames: { "#customer": "customerId" },
      ExpressionAttributeValues: { ":id": { S: "c2" } },
      Limit: 1,
    });
  }
  const res = await client.send(cmd);
  return res.Items?.[0];
}

export async function nestedExprAttrNamesWriteDefersValidation(attrName: string) {
  const input = {
    TableName: "orders",
    IndexName: "by-customer",
    KeyConditionExpression: "#customer = :id",
    ExpressionAttributeNames: { "#other": "createdAt" } as Record<string, string>,
    ExpressionAttributeValues: { ":id": { S: "c1" } },
    Limit: 1,
  };
  input.ExpressionAttributeNames["#customer"] = attrName;
  const res = await client.send(new QueryCommand(input));
  return res.Items?.[0];
}

export async function iifeGuardReturnPreservesScan(useQuery: boolean) {
  let cmd: unknown = new ScanCommand({ TableName: "orders" });
  (() => {
    if (!useQuery) return;
    cmd = new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :p",
      Limit: 1,
    });
  })();
  await client.send(cmd as never);
}

export async function iifeAllPathsReturnQueryClearsScan(useQuery: boolean) {
  let cmd: unknown = new ScanCommand({ TableName: "orders" });
  (() => {
    if (useQuery) {
      cmd = new QueryCommand({
        TableName: "orders",
        KeyConditionExpression: "pk = :p",
        Limit: 1,
      });
      return;
    }
    cmd = new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :p2",
      Limit: 1,
    });
  })();
  await client.send(cmd as never);
}
