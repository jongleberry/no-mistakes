import { BatchGetItemCommand, DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function dynamicTableAndSchemaAdvisory(
  dynamicTableName: string,
  dynamicKeyExpr: string,
  dynamicRequests: Record<string, unknown>,
) {
  const res = await client.send(
    new QueryCommand({
      TableName: dynamicTableName,
      IndexName: "dynamic-or-undeclared-index-on-dynamic-table",
      KeyConditionExpression: dynamicKeyExpr,
      Limit: 1,
    }),
  );

  const batch = await client.send(
    new BatchGetItemCommand({
      RequestItems: dynamicRequests as never,
    }),
  );
  return { res, batch };
}
