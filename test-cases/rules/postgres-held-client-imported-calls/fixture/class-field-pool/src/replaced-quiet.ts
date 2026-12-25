// In each class the field holds something else than the pool that is checked out.
// `replaced-reported.ts` holds the twins, where it is the same pool.
import { Pool, type PoolClient } from "pg";
import { createPool, pool } from "./db";
import { loadLines } from "./load";
import { withTransaction } from "./tx";

export class ModulePoolToClient {
  private db: Pool | PoolClient = pool;

  async run() {
    const client = await pool.connect();
    this.db = client;
    await this.db.query("SELECT 1");
    client.release();
  }

  async inCallback() {
    await withTransaction(pool, async (tx) => {
      this.db = tx;
      await this.db.query("SELECT 1");
    });
  }

  async beforeCallback(client: PoolClient) {
    this.db = client;
    await withTransaction(pool, async () => {
      await this.db.query("SELECT 1");
    });
  }

  async passed() {
    const client = await pool.connect();
    this.db = client;
    await loadLines(this.db);
    client.release();
  }

  async mapped(ids: string[]) {
    const client = await pool.connect();
    this.db = client;
    await Promise.all(ids.map(() => this.db.query("SELECT 1")));
    client.release();
  }

  // Another method may have put a client in the field before this one runs.
  async mayHoldAClient() {
    const client = await pool.connect();
    await this.db.query("SELECT 1");
    client.release();
  }
}

export class ThroughSetter {
  private db: Pool | PoolClient = pool;

  private use(client: PoolClient) {
    this.db = client;
  }

  private begin(client: PoolClient) {
    this.use(client);
  }

  private count() {
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    this.begin(client);
    await this.db.query("SELECT 1");
    await this.count();
    client.release();
  }
}

export class ConstructorChoice {
  private db: Pool | PoolClient = pool;

  constructor(client?: PoolClient) {
    if (client) this.db = client;
  }

  async run() {
    const client = await pool.connect();
    await this.db.query("SELECT 1");
    client.release();
  }
}

export class FactoryToClient {
  private db: Pool | PoolClient;

  constructor() {
    this.db = createPool();
  }

  async run() {
    const client = await this.db.connect();
    this.db = client;
    await this.db.query("SELECT 1");
    client.release();
  }
}

export class FactoryOther {
  private db;

  constructor() {
    this.db = createPool();
  }

  count() {
    return this.db.query("SELECT 1");
  }

  async run(other: FactoryOther) {
    const client = await this.db.connect();
    await other.count();
    client.release();
  }
}

export class PassedAfterWrite {
  constructor(private db: Pool) {}

  private rows() {
    this.db = new Pool();
    return loadLines(this.db);
  }

  async run() {
    const client = await this.db.connect();
    await this.rows();
    client.release();
  }

  async replacedByPattern(next: Pool) {
    const client = await this.db.connect();
    [this.db] = [next];
    await this.db.query("SELECT 1");
    client.release();
  }

  async copiedBefore() {
    const before = this.db;
    this.db = new Pool();
    const client = await this.db.connect();
    await before.query("SELECT 1");
    client.release();
  }
}
