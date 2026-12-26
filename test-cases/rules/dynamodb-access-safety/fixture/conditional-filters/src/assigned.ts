import { DynamoDBClient, QueryCommand, type QueryCommandInput } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export function assignedInIf(filter?: string) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk" };
  if (filter) input.FilterExpression = filter;
  return client.send(new QueryCommand(input));
}

export function assignedInBlock(filter?: string) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk" };
  if (filter) {
    input.FilterExpression = filter;
    input.ExpressionAttributeValues = { ":min": { N: "5" } };
  }
  return client.send(new QueryCommand(input));
}

export function assignedInElse(all: boolean, filter: string) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk" };
  if (all) {
    input.Limit = 10;
  } else {
    input["FilterExpression"] = filter;
  }
  return client.send(new QueryCommand(input));
}

export function assignedInSwitch(state: string, filter: string) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk" };
  switch (state) {
    case "open":
      input.FilterExpression = filter;
      break;
    case "first":
      input.Limit = 1;
      break;
    default:
      break;
  }
  return client.send(new QueryCommand(input));
}

export function cursorAssignedAfterFilter(filter: string, start?: object) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  if (start) input.ExclusiveStartKey = start;
  return client.send(new QueryCommand(input));
}

export function removedInIf(all: boolean, filter: string) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  if (all) delete input.FilterExpression;
  return client.send(new QueryCommand(input));
}

export function cleanCursorOnly(start?: object) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk" };
  if (start) input.ExclusiveStartKey = start;
  return client.send(new QueryCommand(input));
}

export function cleanAssignedAbsent(all: boolean) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk" };
  if (all) input.FilterExpression = undefined;
  return client.send(new QueryCommand(input));
}

export function cleanRemovedInBoth(all: boolean, filter: string) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  if (all) {
    delete input.FilterExpression;
  } else {
    input.FilterExpression = null;
  }
  return client.send(new QueryCommand(input));
}

export function cleanSortKey(filter?: string) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk AND sk > :sk" };
  if (filter) input.FilterExpression = filter;
  return client.send(new QueryCommand(input));
}

export function cleanSortKeyWithFilter(filter?: string) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk" };
  if (filter) {
    input.KeyConditionExpression = "pk = :pk AND sk > :sk";
    input.FilterExpression = filter;
  }
  return client.send(new QueryCommand(input));
}

export function cleanUnknownKey(name: string, filter: string) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk" };
  if (filter) input[name] = filter;
  return client.send(new QueryCommand(input));
}

export function setAgainAfterBothBranches(all: boolean, filter: string) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  if (all) {
    delete input.FilterExpression;
  } else {
    input.FilterExpression = null;
  }
  const run = () => client.send(new QueryCommand(input));
  input.FilterExpression = filter;
  return run();
}

export function cleanSortKeyInItsOwnCondition(from?: string, filter?: string) {
  const input: QueryCommandInput = { TableName: "orders", KeyConditionExpression: "pk = :pk" };
  if (from) input.KeyConditionExpression = "pk = :pk AND sk > :sk";
  if (from && filter) input.FilterExpression = filter;
  return client.send(new QueryCommand(input));
}
