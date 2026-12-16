import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});
const query = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });

export function breaksFromBracedCase(mode) {
  switch (mode) {
    case "list": {
      const local = 1;
      consume(local);
      break;
    }
    default:
      return null;
  }
}

export async function laterFunctionUsesVar() {
  var page = await client.send(query);
  return page.Items;
}
