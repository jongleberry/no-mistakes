import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});
const indexed = {
  TableName: "orders",
  IndexName: "by-customer",
  KeyConditionExpression: "customerId = :customer",
  ExpressionAttributeValues: { ":customer": { S: "customer-1" } },
};

export async function reads(flag: boolean) {
  await client.send(new QueryCommand({ ...indexed, ConsistentRead: flag }));
  await client.send(new QueryCommand({ ...indexed, ConsistentRead: true }));
  await client.send(new QueryCommand({ ...indexed, ConsistentRead: false }));
  await client.send(new QueryCommand(indexed));
  await client.send(new QueryCommand({ ...indexed, ConsistentRead: undefined }));
  await client.send(
    new QueryCommand({
      ...indexed,
      IndexName: "by-status",
      KeyConditionExpression: "pk = :pk",
      ExpressionAttributeValues: { ":pk": { S: "order-1" } },
      ConsistentRead: flag,
    }),
  );
}

export async function maybeOverridden(options: object) {
  await client.send(new QueryCommand({ ...options, ...indexed }));
  await client.send(new QueryCommand({ ...options, ...indexed, ConsistentRead: false }));
}

export async function joined(branch: boolean) {
  let safe;
  let uncertain;
  if (branch) {
    safe = new QueryCommand(indexed);
    uncertain = new QueryCommand(indexed);
  } else {
    safe = new QueryCommand({ ...indexed, ConsistentRead: false });
    uncertain = new QueryCommand({ ...indexed, ConsistentRead: true });
  }
  await client.send(safe);
  await client.send(uncertain);
}
