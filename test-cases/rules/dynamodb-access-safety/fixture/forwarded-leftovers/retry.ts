import { BatchWriteItemCommand, DynamoDBClient } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});

export async function forwards(chunks) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    const { UnprocessedItems: leftovers } = result;
    delete result.UnprocessedItems;
    if (leftovers) return { result, leftovers };
  }
}

export async function differentSend(chunks) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    const earlier = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    const { UnprocessedItems: leftovers } = earlier;
    delete result.UnprocessedItems;
    if (leftovers) return { result, leftovers };
  }
}

export async function overwritten(chunks) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    let { UnprocessedItems: leftovers } = result;
    if (orders.length > 1) leftovers = undefined;
    delete result.UnprocessedItems;
    if (leftovers) return { result, leftovers };
  }
}

export async function readsAfterDelete(chunks) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    delete result.UnprocessedItems;
    const { UnprocessedItems: leftovers } = result;
    if (leftovers) return { result, leftovers };
  }
}

export async function resendsFullBatch(orders) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    const { UnprocessedItems: leftovers } = result;
    delete result.UnprocessedItems;
    if (leftovers) return { result, leftovers };
  }
}

export async function stale(chunks, partial) {
  let leftovers;
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    const { UnprocessedItems: current } = result;
    delete result.UnprocessedItems;
    if (partial) return { result, leftovers };
    leftovers = current;
  }
}

export async function forwardsOrReturnsIntact(chunks, compact) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    if (compact) {
      const { UnprocessedItems: leftovers } = result;
      delete result.UnprocessedItems;
      return { result, leftovers };
    }
    return result;
  }
}

export async function dropsOrReturnsIntact(chunks, compact) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    if (compact) {
      delete result.UnprocessedItems;
      return { ok: true };
    }
    return result;
  }
}

export async function returnsOnlyLeftovers(chunks, compact) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    if (compact) {
      const { UnprocessedItems: leftovers } = result;
      delete result.UnprocessedItems;
      return { leftovers };
    }
    return result;
  }
}

export async function conditionallyForwards(chunks, compact) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    const { UnprocessedItems: leftovers } = result;
    delete result.UnprocessedItems;
    if (compact) return { leftovers };
  }
}

export async function continuesWhenEmpty(chunks) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    const { UnprocessedItems: leftovers } = result;
    delete result.UnprocessedItems;
    if (!leftovers) continue;
    return { leftovers };
  }
}

export async function breaksAfterDiscard(chunks, compact) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    const { UnprocessedItems: leftovers } = result;
    delete result.UnprocessedItems;
    if (compact) return { leftovers };
    break;
  }
}

export async function continuesWhenUndefined(chunks) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    const { UnprocessedItems: leftovers } = result;
    delete result.UnprocessedItems;
    if (leftovers === undefined) continue;
    return { leftovers };
  }
}

export async function continuesOnShadowedComparison(chunks, undefined) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    const { UnprocessedItems: leftovers } = result;
    delete result.UnprocessedItems;
    if (leftovers === undefined) continue;
    return { leftovers };
  }
}

export async function returnsAfterSwitch(chunks, mode, audit) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    const { UnprocessedItems: leftovers } = result;
    delete result.UnprocessedItems;
    switch (mode) {
      case "audit":
        audit();
        break;
      default:
        break;
    }
    return { leftovers };
  }
}

export async function cleanupClearsLeftovers(chunks, mode) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    let { UnprocessedItems: leftovers } = result;
    delete result.UnprocessedItems;
    switch (mode) {
      case "clear":
        try {
          break;
        } finally {
          leftovers = undefined;
        }
      default:
        break;
    }
    return { leftovers };
  }
}

export async function emptyCleanupPreservesLeftovers(chunks, mode) {
  for (const orders of chunks) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    const { UnprocessedItems: leftovers } = result;
    delete result.UnprocessedItems;
    switch (mode) {
      case "preserve":
        try {
          break;
        } finally {
        }
      default:
        break;
    }
    return { leftovers };
  }
}
