import { DynamoDBClient, GetItemCommand, QueryCommand } from "@aws-sdk/client-dynamodb";

interface UserRow {
  id: string;
  name: string;
  get(field: string): unknown;
  update(data: unknown): unknown;
  query(term: string): unknown;
  put(k: string, v: unknown): unknown;
  delete(k: string): unknown;
  scan(term: string): unknown;
}

interface UserRepo {
  db: DynamoDBClient;
  get(id: string): unknown;
  update(id: string, patch: unknown): unknown;
  query(pk: string): unknown;
}

declare const rows: Array<[string, UserRow]>;
declare const rawRows: Array<[string, unknown]>;
declare const repoEntries: Array<[string, UserRepo]>;
declare const serviceEntries: Array<[string, { db: DynamoDBClient; get(id: string): void; update(id: string): void }]>;
declare const flag: boolean;
declare const bus: { send(event: unknown): void };

const ddb = new DynamoDBClient({});

// 1. Everyday new Map(rows) and new Map([...rows]) with get/update/query/put/delete/scan
const userMap = new Map(rows);
userMap.get("u1")?.get("name");
userMap.get("u1")?.update({ name: "Ada" });
userMap.get("u1")?.query("active");
userMap.get("u1")?.put("role", "member");
userMap.get("u1")?.delete("temp");
userMap.get("u1")?.scan("prefix");

const spreadRows = new Map([...rawRows]);
spreadRows.get("u1")?.get("name");
spreadRows.get("u1")?.update({ name: "Grace" });
spreadRows.get("u1")?.query("active");

const mappedRows = new Map(rows.map(([id, row]) => [id, row]));
mappedRows.get("u1")?.get("name");
mappedRows.get("u1")?.update({ name: "Linus" });
mappedRows.get("u1")?.query("active");

// 2. Map of repositories (even when repo type contains a DynamoDBClient field)
const repoMap = new Map<string, UserRepo>(repoEntries);
repoMap.get("users")?.get("u1");
repoMap.get("users")?.update("u1", {});
repoMap.get("users")?.query("pk-1");

const serviceMap = new Map<string, { db: DynamoDBClient; get(id: string): void; update(id: string): void }>(
  serviceEntries,
);
serviceMap.get("orders")?.get("o1");
serviceMap.get("orders")?.update("o1");

// 3. Object.entries of repository objects that merely use a DynamoDBClient internally
const repos = {
  books: {
    get(id: string) {
      return ddb.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: id } } }));
    },
    query(pk: string) {
      return ddb.send(
        new QueryCommand({
          TableName: "Books",
          KeyConditionExpression: "pk = :p",
          ExpressionAttributeValues: { ":p": { S: pk } },
          Limit: 10,
        }),
      );
    },
  },
};
const reposByName = new Map(Object.entries(repos));
reposByName.get("books")?.get("b1");
reposByName.get("books")?.query("shelf-1");

// 4. Generic pass-through / identity helpers on non-client values
const identity = <T>(x: T): T => x;
const pick = <T>(a: T, b: T): T => (flag ? a : b);
identity(userMap).get("u1");
identity(repos.books).get("b2");
identity(bus).send({ event: "created" });
pick(userMap.get("u1"), repos.books)?.get("u2");

// 5. Cache class wrapping new Map(initialEntries)
class RowCache {
  private readonly store: Map<string, UserRow>;
  constructor(initial: Array<[string, UserRow]>) {
    this.store = new Map(initial);
  }
  get(id: string) {
    return this.store.get(id);
  }
  update(id: string, row: UserRow) {
    this.store.set(id, row);
  }
  delete(id: string) {
    this.store.delete(id);
  }
}
const cache = new RowCache(rows);
cache.get("u1")?.update({});
cache.delete("u1");

// 6. Shadowed DynamoDBClient and Map classes stay completely quiet
function shadowedTypes() {
  class DynamoDBClient {
    scan(_input: unknown) {}
  }
  class Map {
    constructor(_x: unknown[]) {}
    get(_k: string) {
      return new DynamoDBClient();
    }
  }
  const fakeEntries: Array<[string, DynamoDBClient]> = [];
  const fakeMap = new Map(fakeEntries);
  fakeMap.get("a").scan({ TableName: "Local" });
}
shadowedTypes();

// 7. typeof non-client casts, annotations, and Object.entries casts stay quiet
const defaults = { id: "d1", name: "default" };
declare const anyRows: Array<[string, any]>;

const typeofCastOrdinary = new Map(rows);
const _castRow = typeofCastOrdinary.get("a") as typeof defaults;
void _castRow;
typeofCastOrdinary.get("b")?.update({ name: "Ada" });

const typeofAnnOrdinary = new Map(anyRows);
const _annRow: typeof defaults | undefined = typeofAnnOrdinary.get("a");
void _annRow;
typeofAnnOrdinary.get("b")?.update({ name: "Grace" });

const typeofObjEntriesOrdinary = new Map(
  Object.entries(repos as unknown as Record<string, typeof defaults>),
);
typeofObjEntriesOrdinary.get("books")?.get("b1");
