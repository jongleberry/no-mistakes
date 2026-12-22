import { BatchWriteItemCommand, DynamoDBClient } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function stop(groups) {
  for (const group of groups) {
    const response = await client.send(new BatchWriteItemCommand({ RequestItems: group }));
    if (response.UnprocessedItems && Object.keys(response.UnprocessedItems).length > 0) {
      break;
    }
  }
}

export async function skip(groups) {
  for (const group of groups) {
    const response = await client.send(new BatchWriteItemCommand({ RequestItems: group }));
    if (response.UnprocessedItems && Object.keys(response.UnprocessedItems).length > 0) {
      continue;
    }
  }
}

export async function early(groups) {
  for (const group of groups) {
    const response = await client.send(new BatchWriteItemCommand({ RequestItems: group }));
    if (response.UnprocessedItems && Object.keys(response.UnprocessedItems).length > 0) {
      return;
    }
  }
}

export async function empty(groups) {
  for (const group of groups) {
    const response = await client.send(new BatchWriteItemCommand({ RequestItems: group }));
    if (response.UnprocessedItems && Object.keys(response.UnprocessedItems).length > 0) {
      return null;
    }
  }
}

export async function failure(groups) {
  for (const group of groups) {
    const response = await client.send(new BatchWriteItemCommand({ RequestItems: group }));
    if (response.UnprocessedItems && Object.keys(response.UnprocessedItems).length > 0) {
      return new Error("delivery incomplete");
    }
  }
}

export async function forward(groups) {
  for (const group of groups) {
    const response = await client.send(new BatchWriteItemCommand({ RequestItems: group }));
    if (response.UnprocessedItems && Object.keys(response.UnprocessedItems).length > 0) {
      return response.UnprocessedItems;
    }
  }
}

export async function abort(groups) {
  for (const group of groups) {
    const response = await client.send(new BatchWriteItemCommand({ RequestItems: group }));
    if (response.UnprocessedItems && Object.keys(response.UnprocessedItems).length > 0) {
      throw new Error("delivery incomplete");
    }
  }
}

export async function record(groups) {
  for (const group of groups) {
    const response = await client.send(new BatchWriteItemCommand({ RequestItems: group }));
    if (response.UnprocessedItems && Object.keys(response.UnprocessedItems).length > 0) {
      console.warn("delivery incomplete");
    }
  }
}

export async function delegate(groups, notify) {
  for (const group of groups) {
    const response = await client.send(new BatchWriteItemCommand({ RequestItems: group }));
    if (response.UnprocessedItems && Object.keys(response.UnprocessedItems).length > 0) {
      notify(response.UnprocessedItems);
    }
  }
}

export async function transform(groups, summarize) {
  for (const group of groups) {
    const response = await client.send(new BatchWriteItemCommand({ RequestItems: group }));
    if (response.UnprocessedItems && Object.keys(response.UnprocessedItems).length > 0) {
      return summarize(response.UnprocessedItems);
    }
  }
}
