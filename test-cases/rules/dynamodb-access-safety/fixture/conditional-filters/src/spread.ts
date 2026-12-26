import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

type Key = Record<string, { S: string }>;

export function filterInAnd(filter?: string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ...(filter && { FilterExpression: filter }) }));
}

export function filterInTernary(filter?: string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ...(filter ? { FilterExpression: filter } : {}) }));
}

export function filterOrUndefined(filter?: string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ...(filter ? { FilterExpression: filter } : undefined) }));
}

export function filterWithNames(open: boolean) {
  return client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "#pk = :pk",
      ExpressionAttributeNames: { "#pk": "pk", ...(open && { "#state": "state" }) },
      ...(open && { FilterExpression: "#state = :open" }),
    }),
  );
}

export function filterInNestedCondition(open: boolean, filter?: string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ...(open && (filter ? { FilterExpression: filter } : null)) }));
}

export function cursorBeforeFilter(filter: string, start?: Key) {
  return client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :pk",
      ...(start && { ExclusiveStartKey: start }),
      FilterExpression: filter,
    }),
  );
}

export function cursorAfterFilter(filter: string, start?: Key) {
  return client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :pk",
      FilterExpression: filter,
      ...(start && { ExclusiveStartKey: start }),
    }),
  );
}

export function sameKeyConditionInBoth(open: boolean) {
  return client.send(
    new QueryCommand({
      TableName: "orders",
      ...(open
        ? { KeyConditionExpression: "pk = :pk", FilterExpression: "amount > :min" }
        : { KeyConditionExpression: "pk = :pk" }),
    }),
  );
}

export function cleanUnknownObject(on: boolean, extra: object) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ...(on && extra) }));
}

export function cleanUnknownFallback(filter: string, extra: object) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ...(filter ? { FilterExpression: filter } : extra) }));
}

export function cleanUnknownAfterFilter(filter: string, on: boolean, extra: object) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter, ...(on && extra) }));
}

export function cleanCursorOnly(start?: Key) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ...(start && { ExclusiveStartKey: start }) }));
}

export function cleanAbsentInBoth(open: boolean) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ...(open ? { FilterExpression: undefined } : {}) }));
}

export function cleanRemovedLater(filter?: string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ...(filter && { FilterExpression: filter }), FilterExpression: undefined }));
}

export function cleanSortKey(filter?: string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk AND sk > :sk", ...(filter && { FilterExpression: filter }) }));
}

export function cleanSortKeyWithFilter(filter?: string) {
  return client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :pk",
      ...(filter && { KeyConditionExpression: "pk = :pk AND sk > :sk", FilterExpression: filter }),
    }),
  );
}
