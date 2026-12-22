import { DynamoDBClient, GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

declare const logger: { send(event: unknown): void };
declare const others: any[];
const key = { TableName: "Books", Key: { id: { S: "1" } } };

// 1. A non-client written through a parameter.
class ByParameter {
  #client = new DynamoDBClient({});
  reset(other: ByParameter) {
    other.#client = logger as any;
  }
  read() {
    this.#client.send(new GetItemCommand(key));
  }
}

// 2. A non-client written through `const self = this`.
class BySelf {
  static #client = new DynamoDBClient({});
  static reset() {
    const self = this;
    self.#client = logger as any;
  }
  static read() {
    BySelf.#client.send(new GetItemCommand(key));
  }
}

// 3. Other receivers: an element, a non-null assertion, destructuring and `for`.
class ByElement {
  #client = new DynamoDBClient({});
  reset(list: any) {
    list[0].#client = logger;
  }
  read() {
    this.#client.send(new GetItemCommand(key));
  }
}
class ByNonNull {
  #client = new DynamoDBClient({});
  reset(other?: ByNonNull) {
    other!.#client = logger as any;
  }
  read() {
    this.#client.send(new GetItemCommand(key));
  }
}
class ByDestructure {
  #client = new DynamoDBClient({});
  reset() {
    [this.#client] = others;
  }
  read() {
    this.#client.send(new GetItemCommand(key));
  }
}
class ByForOf {
  #client = new DynamoDBClient({});
  reset() {
    for (this.#client of others) break;
  }
  read() {
    this.#client.send(new GetItemCommand(key));
  }
}

// 4. A proven client written through an alias or parameter stays ordinary code.
class CleanAlias {
  #db = new DynamoDBClient({});
  init() {
    const self = this;
    self.#db = new DynamoDBClient({});
  }
  adopt(other: CleanAlias) {
    other.#db = new DynamoDBClient({});
  }
  read() {
    this.#db.send(new GetItemCommand(key));
    this.#db.send(new ScanCommand({ TableName: "Books" }));
  }
}
// The writes above to `other.#client` count for every class declaring `#client`.
class SharesName {
  #client = new DynamoDBClient({});
  read() {
    this.#client.send(new GetItemCommand(key));
  }
}

// 5. A lazy client filled only through an alias.
class LazyAlias {
  #lazy: DynamoDBClient | undefined;
  init() {
    const self = this;
    self.#lazy = new DynamoDBClient({});
  }
  read() {
    this.#lazy!.send(new GetItemCommand(key));
    this.#lazy!.send(new ScanCommand({ TableName: "Books" }));
  }
}

// 6. A write through a known instance of another class does not spread.
class Unrelated {
  #cache: unknown;
  set(value: unknown) {
    this.#cache = value;
  }
}
const known = new Unrelated();
known.set(logger);
class Untouched {
  #cache = new DynamoDBClient({});
  read() {
    this.#cache.send(new GetItemCommand(key));
  }
}
