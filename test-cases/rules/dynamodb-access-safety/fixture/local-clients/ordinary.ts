import {
  DynamoDBClient,
  GetItemCommand,
  PutItemCommand,
  QueryCommand,
} from "@aws-sdk/client-dynamodb";

interface ExpressApp {
  locals: { db?: DynamoDBClient };
  get(path: string, handler: () => unknown): void;
  put(path: string, handler: () => unknown): void;
  delete(path: string, handler: () => unknown): void;
}
declare function express(): ExpressApp;
declare const key: string;
declare function observe(v: unknown): void;

const ddb = new DynamoDBClient({});

// 1. Express app factory that attaches/uses a client without returning one
function createApp() {
  const app = express();
  app.locals.db = ddb;
  app.get("/books", () =>
    ddb.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } })),
  );
  return app;
}
const app = createApp();
app.get("/health", () => "ok");
app.put("/health", () => "ok");
app.delete("/health", () => "ok");

let mutableApp = createApp();
mutableApp.get("/ready", () => "ok");

// 2. Repository object with get, put, and query methods
const bookRepo = {
  get(id: string) {
    return ddb.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: id } } }));
  },
  put(id: string) {
    return ddb.send(new PutItemCommand({ TableName: "Books", Item: { id: { S: id } } }));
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
};
bookRepo.get("b1");
bookRepo.put("b1");
bookRepo.query("shelf-1");

const api = {
  books: {
    get: (id: string) =>
      ddb.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: id } } })),
    put: (id: string) =>
      ddb.send(new PutItemCommand({ TableName: "Books", Item: { id: { S: id } } })),
    query: (pk: string) =>
      ddb.send(
        new QueryCommand({
          TableName: "Books",
          KeyConditionExpression: "pk = :p",
          ExpressionAttributeValues: { ":p": { S: pk } },
          Limit: 5,
        }),
      ),
  },
};
api.books.get("b2");
api.books.put("b2");
api.books.query("shelf-2");

function createRepo() {
  return {
    get: (id: string) =>
      ddb.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: id } } })),
    put: (id: string) =>
      ddb.send(new PutItemCommand({ TableName: "Books", Item: { id: { S: id } } })),
    query: (pk: string) =>
      ddb.send(
        new QueryCommand({
          TableName: "Books",
          KeyConditionExpression: "pk = :p",
          ExpressionAttributeValues: { ":p": { S: pk } },
          Limit: 5,
        }),
      ),
  };
}
const repo = createRepo();
repo.get("b3");
repo.put("b3");
repo.query("shelf-3");

// 3. Async loader that queries DynamoDB and returns a Map
async function loadBooks() {
  await ddb.send(
    new QueryCommand({
      TableName: "Books",
      KeyConditionExpression: "pk = :p",
      ExpressionAttributeValues: { ":p": { S: "shelf-1" } },
      Limit: 10,
    }),
  );
  return new Map<string, { title: string }>();
}
export async function readLoaded() {
  const books = await loadBooks();
  let mutableBooks = await loadBooks();
  observe(books.get("b1"));
  observe(mutableBooks.get("b2"));
}

// 4. Cache class holding a Map and using the client
class BookCache {
  private readonly items = new Map<string, string>();
  async get(id: string) {
    await ddb.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: id } } }));
    return this.items.get(id);
  }
  delete(id: string) {
    this.items.delete(id);
  }
}
const createCache = () => new BookCache();
const cache = createCache();
let altCache = new BookCache();
void cache.get("b1");
cache.delete("b1");
void altCache.get("b2");

// 5. Service class keeping the client in a private field
async function fetchBook(db: DynamoDBClient, id: string) {
  return db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: id } } }));
}
async function putBook(db: DynamoDBClient, id: string) {
  return db.send(new PutItemCommand({ TableName: "Books", Item: { id: { S: id } } }));
}
class BookService {
  readonly #client: DynamoDBClient;
  constructor(client: DynamoDBClient) {
    this.#client = client;
  }
  get(id: string) {
    return fetchBook(this.#client, id);
  }
  update(id: string) {
    return putBook(this.#client, id);
  }
}
const createBookService = () => new BookService(ddb);
const service = createBookService();
let altService = new BookService(ddb);
void service.get("b1");
void service.update("b1");
void altService.get("b2");

// 6. Map and non-const sweeps: values that use a client without being one
const emptyMap = new Map<string, string>();
observe(emptyMap.get(key));
const actionMap = new Map([
  [
    "get",
    () => ddb.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "m1" } } })),
  ],
]);
observe(actionMap.get("get"));
let label = "none";
label = key;
observe(label);
