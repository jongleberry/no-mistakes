import { DynamoDBClient, GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

declare const more: boolean;
const key = { TableName: "Books", Key: { id: { S: "1" } } };

// 1. Direct recursion proves nothing.
class Direct {
  get() {
    return this.get();
  }
}
const direct = new Direct();
direct.get().send(new GetItemCommand(key));

// 2. Mutual recursion with one client return: neither method is proven.
class Mutual {
  a() {
    if (more) return new DynamoDBClient({});
    return this.b();
  }
  b() {
    return this.a();
  }
  send(command: unknown) {
    this.b().send(command);
  }
}
const mutual = new Mutual();
mutual.a().send(new GetItemCommand(key));
// The partner that only returns the other one keeps the client evidence too.
declare const anyCommand: any;
mutual.b().send(anyCommand);

// 3. Static methods.
class Statics {
  static a() {
    return Statics.b();
  }
  static b() {
    return this.a();
  }
}
Statics.a().send(new GetItemCommand(key));

class Named {
  static a() {
    if (more) return new DynamoDBClient({});
    return Named.b();
  }
  static b(): any {
    return Named.a();
  }
}
Named.b().send(anyCommand);

// 4. A recursive walker that has nothing to do with DynamoDB.
type Node = { left?: Node; right?: Node };
class Walker {
  walk(node: Node): number {
    if (!node.left) return 0;
    if (more) return this.walk(node.left);
    return this.visit(node.right ?? node.left);
  }
  visit(node: Node): number {
    return more ? this.walk(node) : this.visit(node);
  }
}
const walker = new Walker();
walker.walk({});
// Sends that are not DynamoDB stay quiet on a recursive result.
declare const socket: { write(n: number): void };
socket.write(walker.walk({}));

// 5. Recursion through a getter.
class Getter {
  get client(): unknown {
    return this.load();
  }
  load(): unknown {
    return this.client;
  }
}
new Getter().load();

// 6. Recursion through a field initializer.
class Initializer {
  #client = this.make();
  make(): any {
    return this.#client;
  }
  read() {
    this.#client.send(new GetItemCommand(key));
  }
}
new Initializer().read();

// 7. Recursion through a factory function that calls the method.
function load() {
  return repo.get();
}
class Repo {
  get(): any {
    return load();
  }
}
const repo = new Repo();
load().send(new GetItemCommand(key));

// 8. A recursive method next to a proven one still resolves the proven one.
class Mixed {
  make() {
    return new DynamoDBClient({});
  }
  again(): any {
    return this.again();
  }
}
const mixed = new Mixed();
mixed.make().send(new ScanCommand({ TableName: "Books" }));
