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

export async function partialUnknownAliasStillRejectsBadPk(sortKeyName: string) {
  const res = await client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk > :p AND #range = :r",
      ExpressionAttributeNames: { "#range": sortKeyName },
      ExpressionAttributeValues: { ":p": { S: "1" }, ":r": { S: "2" } },
      Limit: 1,
    }),
  );
  return res.Items?.[0];
}

export async function returningIfArmDoesNotLeakScan(enabled: boolean) {
  let cmd: unknown = new ScanCommand({ TableName: "orders" });
  if (!enabled) {
    return;
  } else {
    cmd = new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :p",
      Limit: 1,
    });
  }
  await client.send(cmd as never);

  let cmd2: unknown = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p",
    Limit: 1,
  });
  if (!enabled) {
    cmd2 = new ScanCommand({ TableName: "orders" });
    return;
  }
  await client.send(cmd2 as never);
}

export async function joinedAliasMapPreservesSharedWrongKeyAlias(flag: boolean) {
  let cmd = new QueryCommand({
    TableName: "orders",
    IndexName: "by-customer",
    KeyConditionExpression: "#customer = :id",
    ExpressionAttributeNames: { "#customer": "status", "#projected": "a" },
    ProjectionExpression: "#projected",
    ExpressionAttributeValues: { ":id": { S: "c1" } },
    Limit: 1,
  });
  if (flag) {
    cmd = new QueryCommand({
      TableName: "orders",
      IndexName: "by-customer",
      KeyConditionExpression: "#customer = :id",
      ExpressionAttributeNames: { "#customer": "status", "#projected": "b" },
      ProjectionExpression: "#projected",
      ExpressionAttributeValues: { ":id": { S: "c2" } },
      Limit: 1,
    });
  }
  const res = await client.send(cmd);
  return res.Items?.[0];
}

export async function allowedScanIifeStillFlagsInvalidQuery(exportAll: boolean) {
  let cmd: unknown = new ScanCommand({ TableName: "orders" });
  (() => {
    if (exportAll) return;
    cmd = new QueryCommand({
      TableName: "orders",
      IndexName: "missing-index",
      KeyConditionExpression: "pk = :p",
      Limit: 1,
    });
  })();
  await client.send(cmd as never);
}

export async function iifeTryFinallyReplacesScanWithQuery(flag: boolean) {
  let cmd: unknown = new ScanCommand({ TableName: "orders" });
  (() => {
    try {
      return;
    } finally {
      cmd = new QueryCommand({
        TableName: "orders",
        KeyConditionExpression: "pk = :p",
        Limit: 1,
      });
    }
  })();
  await client.send(cmd as never);

  let cmd2: unknown = new ScanCommand({ TableName: "orders" });
  (() => {
    try {
      if (flag) return;
      cmd2 = new ScanCommand({ TableName: "orders" });
    } finally {
      void flag;
    }
    cmd2 = new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :p",
      Limit: 1,
    });
  })();
  await client.send(cmd2 as never);
}

export async function branchAndTryCatchJoinCoverage(
  flag: boolean,
  sortKeyName: string,
  extraNames: Record<string, string>,
  dynamicCmd: unknown,
) {
  let cmd: unknown = new ScanCommand({ TableName: "orders" });
  if (flag) {
    cmd = new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :p",
      Limit: 1,
    });
  } else {
    return;
  }
  await client.send(cmd as never);

  let catchCmd: unknown = new ScanCommand({ TableName: "orders" });
  try {
    catchCmd = new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :p",
      Limit: 1,
    });
  } catch {
    return;
  } finally {
    void flag;
  }
  await client.send(catchCmd as never);

  let multiExitCmd: unknown = new ScanCommand({ TableName: "orders" });
  (() => {
    try {
      if (flag) {
        const inner = "orders";
        void inner;
        return;
      }
      return;
    } finally {
      multiExitCmd = new QueryCommand({
        TableName: "orders",
        KeyConditionExpression: "pk = :p",
        Limit: 1,
      });
    }
  })();
  await client.send(multiExitCmd as never);

  let mixedDyn: unknown = dynamicCmd;
  if (flag) {
    mixedDyn = new ScanCommand({ TableName: "orders" });
  }
  await client.send(mixedDyn as never);

  let aliasSpread = new QueryCommand({
    TableName: "orders",
    IndexName: "by-customer",
    KeyConditionExpression: "#customer = :id",
    ExpressionAttributeNames: { "#customer": "customerId", "#dyn": sortKeyName },
    Limit: 1,
  });
  if (flag) {
    aliasSpread = new QueryCommand({
      TableName: "orders",
      IndexName: "by-customer",
      KeyConditionExpression: "#customer = :id",
      ExpressionAttributeNames: { ...extraNames, "#customer": "customerId" },
      Limit: 1,
    });
  }
  await client.send(aliasSpread);

  let throwCmd: unknown = new ScanCommand({ TableName: "orders" });
  try {
    (() => {
      throw new Error("abort");
    })();
  } catch {
    throwCmd = new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :p",
      Limit: 1,
    });
  }
  await client.send(throwCmd as never);
}

export async function caughtThrowPreservesScan(exportAll: boolean) {
  let cmd: unknown = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p",
    Limit: 1,
  });
  try {
    if (exportAll) {
      cmd = new ScanCommand({ TableName: "orders" });
      throw new Error("use fallback");
    }
  } catch {
    void exportAll;
  }
  await client.send(cmd as never);
}

export async function switchReturnDoesNotHideOtherCases(enabled: boolean, mode: string) {
  let cmd: unknown = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p",
    Limit: 1,
  });
  if (enabled) {
    switch (mode) {
      case "skip":
        return;
      default:
        cmd = new ScanCommand({ TableName: "orders" });
    }
  }
  await client.send(cmd as never);

  let cmd2: unknown = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p",
    Limit: 1,
  });
  switch (mode) {
    case "scan":
      cmd2 = new ScanCommand({ TableName: "orders" });
      break;
  }
  await client.send(cmd2 as never);

  let cmd3: unknown = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p",
    Limit: 1,
  });
  if (enabled) {
    switch (mode) {
      case "a":
        cmd3 = new ScanCommand({ TableName: "orders" });
        return;
      default:
        return;
    }
  }
  await client.send(cmd3 as never);
}

export async function loopBreakAndContinuePreserveScan(enabled: boolean, selected: boolean) {
  let cmd: unknown = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p",
    Limit: 1,
  });
  while (enabled) {
    cmd = new ScanCommand({ TableName: "orders" });
    if (selected) break;
    return;
  }
  await client.send(cmd as never);

  let cmd2: unknown = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p",
    Limit: 1,
  });
  for (let i = 0; i < 1; i++) {
    cmd2 = new ScanCommand({ TableName: "orders" });
    if (selected) break;
    return;
  }
  await client.send(cmd2 as never);

  let cmd3: unknown = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p",
    Limit: 1,
  });
  outer: for (let i = 0; i < 2; i++) {
    if (selected) {
      cmd3 = new ScanCommand({ TableName: "orders" });
      continue outer;
    }
    return;
  }
  await client.send(cmd3 as never);

  let cmd4: unknown = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p",
    Limit: 1,
  });
  while (true) {
    if (selected) {
      cmd4 = new ScanCommand({ TableName: "orders" });
      continue;
    }
    cmd4 = new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :p",
      Limit: 1,
    });
    break;
  }
  await client.send(cmd4 as never);
}

export async function switchVarHoistsScanToFunctionScope(mode: string) {
  switch (mode) {
    case "all":
      var cmd: unknown = new ScanCommand({ TableName: "orders" });
      break;
    default:
      return;
  }
  await client.send(cmd as never);

  switch (mode) {
    case "safe":
      break;
    case "all":
      var cmd2: unknown = new ScanCommand({ TableName: "orders" });
      break;
  }
  await client.send(cmd2 as never);
}

export async function multilineSpreadQueryWarnings(paging: Record<string, unknown>) {
  const r1 = await client.send(
    new QueryCommand({
      ...paging,
      TableName: "orders",
      KeyConditionExpression: "pk = :pk\nAND\nsk >= :start",
      FilterExpression: "amount > :min",
      Limit: 1,
    }),
  );
  const r2 = await client.send(
    new QueryCommand({
      ...paging,
      TableName: "orders",
      KeyConditionExpression: "sk BETWEEN :a AND :b",
      FilterExpression: "amount > :min",
      Limit: 1,
    }),
  );
  return [r1.Items, r2.Items];
}

export async function continueAssignThenBreakSendsScan() {
  let cmd: unknown;
  while (true) {
    if (cmd) break;
    cmd = new ScanCommand({ TableName: "orders" });
    continue;
  }
  await client.send(cmd as never);
}

export async function forUpdateDoesNotHideFirstBreakScan(ready: boolean) {
  let cmd: unknown = new ScanCommand({ TableName: "orders" });
  for (
    ;
    ;
    cmd = new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :p",
      Limit: 1,
    })
  ) {
    if (ready) break;
  }
  await client.send(cmd as never);
}

export async function finallySendsScanReturnedFromSwitch(mode: string) {
  let cmd: unknown = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p",
    Limit: 1,
  });
  try {
    switch (mode) {
      default:
        cmd = new ScanCommand({ TableName: "orders" });
        return;
    }
  } finally {
    await client.send(cmd as never);
  }
}

export async function finallySendsScanThrownWithoutCatch(skip: boolean) {
  let cmd: unknown = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p",
    Limit: 1,
  });
  try {
    if (skip) return;
    cmd = new ScanCommand({ TableName: "orders" });
    throw new Error("scan");
  } finally {
    await client.send(cmd as never);
  }
}

export async function finallySendsScanBeforeLoopBreak(failed: boolean) {
  let cmd: unknown = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :p",
    Limit: 1,
  });
  while (true) {
    try {
      if (failed) throw new Error("fail");
      cmd = new ScanCommand({ TableName: "orders" });
      break;
    } finally {
      await client.send(cmd as never);
    }
  }
}

export async function finallyAssignsLoopLocal() {
  let cmd: unknown = new ScanCommand({ TableName: "orders" });
  while (true) {
    let cmd: unknown;
    try {
      break;
    } finally {
      cmd = new QueryCommand({
        TableName: "orders",
        KeyConditionExpression: "pk = :p",
        Limit: 1,
      });
    }
  }
  await client.send(cmd as never);
}

export async function finallySendsLoopLocalOnContinue(failed: boolean) {
  do {
    let cmd: unknown = new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :p",
      Limit: 1,
    });
    try {
      if (failed) throw new Error("fail");
      cmd = new ScanCommand({ TableName: "orders" });
      continue;
    } finally {
      await client.send(cmd as never);
    }
  } while (false);
}
