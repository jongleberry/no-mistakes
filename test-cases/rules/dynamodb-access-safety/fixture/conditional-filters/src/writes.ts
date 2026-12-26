import { DynamoDBClient, PutItemCommand, TransactWriteItemsCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export function conditionBesideItemWithoutTenant(id: string, once: boolean) {
  return client.send(
    new PutItemCommand({
      TableName: "receipts",
      Item: { pk: { S: id } },
      ...(once && { ConditionExpression: "attribute_not_exists(pk)" }),
    }),
  );
}

export function cleanConditionBesideItem(id: string, tenant: string, once: boolean) {
  return client.send(
    new PutItemCommand({
      TableName: "receipts",
      Item: { pk: { S: id }, tenantId: { S: tenant } },
      ...(once && { ConditionExpression: "attribute_not_exists(pk)" }),
    }),
  );
}

export function unresolvedItemPerBranch(id: string, tenant: string, shared: boolean) {
  return client.send(
    new PutItemCommand({
      TableName: "receipts",
      ...(shared ? { Item: { pk: { S: id } } } : { Item: { pk: { S: id }, tenantId: { S: tenant } } }),
    }),
  );
}

export function duplicateBeforeConditionalToken(token?: string) {
  return client.send(
    new TransactWriteItemsCommand({
      TransactItems: [
        { Delete: { TableName: "orders", Key: { pk: { S: "a" } } } },
        { Delete: { TableName: "orders", Key: { pk: { S: "a" } } } },
      ],
      ...(token && { ClientRequestToken: token }),
    }),
  );
}
