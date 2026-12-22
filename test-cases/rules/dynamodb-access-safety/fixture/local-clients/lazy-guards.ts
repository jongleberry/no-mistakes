import { DynamoDBClient, GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

// 1. A `has` guard on a Set sits next to a lazy client: the Set guard proves nothing about clients.
const warned = new Set<string>();
let warnedClient: DynamoDBClient | undefined;
export function readAfterSetGuard(region: string) {
  if (!warned.has(region)) {
    warned.add(region);
  }
  if (!warnedClient) {
    warnedClient = new DynamoDBClient({ region });
  }
  warnedClient.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }));
  warnedClient.send(new ScanCommand({ TableName: "Books" }));
}

// 2. A private-field guard through a parameter rather than the class binding.
export class Registry {
  static #client: DynamoDBClient | undefined;
  static read(other: typeof Registry) {
    if (!Registry.#client) Registry.#client = new DynamoDBClient({});
    if (other.#client) {
      other.#client.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
    }
    Registry.#client.send(new ScanCommand({ TableName: "Books" }));
  }
}

// 3. A factory that only reads the Map has no proof the entry exists.
const peekPool = new Map<string, DynamoDBClient>();
export function fill(region: string) {
  peekPool.set(region, new DynamoDBClient({ region }));
}
function peek(region: string) {
  return peekPool.get(region);
}
peek("us-east-1")!.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "3" } } }));
