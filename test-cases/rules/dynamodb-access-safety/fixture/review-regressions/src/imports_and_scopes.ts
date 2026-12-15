import * as ddbNs from "@aws-sdk/client-dynamodb";
import { DynamoDBClient, ScanCommand as DdbScan } from "@aws-sdk/client-dynamodb";
import { ScanCommand } from "./unrelated-cli";

const client = new DynamoDBClient({});

export async function unrelatedCliCommand() {
  return new ScanCommand({ target: "cli" });
}

export async function namespaceAndAliasedScan() {
  const nsCmd = new ddbNs.ScanCommand({ TableName: "orders" });
  const a = await client.send(nsCmd);
  const b = await client.send(new DdbScan({ TableName: "orders" }));
  return { a, b };
}

export async function blockAndParamCommandScoping(otherFn: (x: unknown) => unknown) {
  {
    const scopedCmd = new DdbScan({ TableName: "orders" });
    void scopedCmd;
  }
  {
    const scopedCmd = otherFn({ anything: true });
    await client.send(scopedCmd as never);
  }
  let reassigned: unknown = new DdbScan({ TableName: "orders" });
  reassigned = otherFn({ safe: true });
  await client.send(reassigned as never);
}

export async function paramShadowsTopCommand(scopedCmd: unknown) {
  return client.send(scopedCmd as never);
}
