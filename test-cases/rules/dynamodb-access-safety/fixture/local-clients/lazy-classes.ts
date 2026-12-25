import { DynamoDBClient, GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

declare const bus: { send(event: unknown): void };

// 1. JS private static field (#client)
export class StaticHashHolder {
  static #client: DynamoDBClient | undefined;

  static getClient() {
    if (StaticHashHolder.#client) return StaticHashHolder.#client;
    StaticHashHolder.#client = new DynamoDBClient({});
    return StaticHashHolder.#client;
  }

  static read() {
    if (StaticHashHolder.#client) {
      StaticHashHolder.#client.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1a" } } }));
    }
    (this.#client ??= new DynamoDBClient({})).send(
      new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }),
    );
    this.#client.send(new ScanCommand({ TableName: "Books" }));
  }
}
const wrapStatic = () => StaticHashHolder.getClient();
wrapStatic().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
StaticHashHolder.getClient().send(new ScanCommand({ TableName: "Books" }));

// 2. TS private static field
export class StaticTsHolder {
  private static client: DynamoDBClient | null = null;

  static getClient() {
    if (!StaticTsHolder.client) {
      StaticTsHolder.client = new DynamoDBClient({});
    }
    return StaticTsHolder.client;
  }
}
StaticTsHolder.getClient().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "3" } } }));
StaticTsHolder.getClient().send(new ScanCommand({ TableName: "Books" }));

// 3. JS private instance field (#client)
export class InstanceHashRepo {
  #client: DynamoDBClient | undefined;

  getClient() {
    return (this.#client ??= new DynamoDBClient({}));
  }

  read() {
    this.getClient().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "4" } } }));
    this.getClient().send(new ScanCommand({ TableName: "Books" }));
  }
}
const hashRepo = new InstanceHashRepo();
const wrapInst = () => hashRepo.getClient();
wrapInst().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "5" } } }));

// 4. TS private instance field
export class InstanceTsRepo {
  private client: DynamoDBClient | null = null;

  read() {
    if (!this.client) {
      this.client = new DynamoDBClient({});
    }
    this.client.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "6" } } }));
    this.client.send(new ScanCommand({ TableName: "Books" }));
  }
}

// Counter-cases (must stay unresolved)
export class PublicFieldHolder {
  client: DynamoDBClient | undefined;

  read() {
    this.client ??= new DynamoDBClient({});
    this.client.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u1" } } }));
  }
}

export class PollutedHashHolder {
  static #client: { send(cmd: unknown): void } | undefined;

  static clobber() {
    this.#client = bus;
  }

  static read() {
    this.#client ??= new DynamoDBClient({});
    this.#client.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u2" } } }));
  }
}

export class ExternallyMutatedTsHolder {
  private client: DynamoDBClient | undefined;

  read() {
    this.client ??= new DynamoDBClient({});
    this.client.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u3" } } }));
  }
}
const mutRepo = new ExternallyMutatedTsHolder();
(mutRepo as unknown as { client: unknown }).client = bus;

export class UnguardedHashHolder {
  #client: DynamoDBClient | undefined;

  init() {
    this.#client = new DynamoDBClient({});
  }

  read() {
    this.#client.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "u4" } } }));
  }
}
