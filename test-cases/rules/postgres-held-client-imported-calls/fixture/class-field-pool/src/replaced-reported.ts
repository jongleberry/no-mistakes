// The twins of `replaced-quiet.ts`: a write does not hide a query on the pool that is
// checked out. Each class or method has one finding.
import { Pool, type PoolClient } from "pg";
import { createPool, pool } from "./db";
import { loadLines } from "./load";
import { withTransaction } from "./tx";

export class ModulePoolToClient {
  private db: Pool | PoolClient = pool;

  async directly() {
    const client = await pool.connect();
    this.db = client;
    await pool.query("SELECT 1");
    client.release();
  }

  async writeAfterQuery() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1");
    this.db = client;
    client.release();
  }

  async writeBeforeCheckout(next: Pool) {
    this.db = next;
    const client = await this.db.connect();
    await this.db.query("SELECT 1");
    client.release();
  }

  async writeBeforeCallback(next: Pool) {
    this.db = next;
    await withTransaction(this.db, async () => {
      await this.db.query("SELECT 1");
    });
  }

  async writeBeforeHelper(next: Pool) {
    this.db = next;
    const client = await this.db.connect();
    await this.count();
    client.release();
  }

  private count() {
    return this.db.query("SELECT 1");
  }
}

export class NeverWritten {
  private db = pool;

  async field() {
    const client = await pool.connect();
    await this.db.query("SELECT 1");
    client.release();
  }

  async mapped(ids: string[]) {
    const client = await pool.connect();
    await Promise.all(ids.map(() => this.db.query("SELECT 1")));
    client.release();
  }
}

export class ThroughSetter {
  private db: Pool | PoolClient = pool;

  private use(next: Pool) {
    this.db = next;
  }

  async run(next: Pool) {
    this.use(next);
    const client = await this.db.connect();
    await this.db.query("SELECT 1");
    client.release();
  }
}

export class Factory {
  private db;

  constructor() {
    this.db = createPool();
  }

  count() {
    return this.db.query("SELECT 1");
  }

  async direct() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1");
    client.release();
  }

  async sameInstance() {
    const client = await this.db.connect();
    await this.count();
    client.release();
  }
}

export class PassedAfterWrite {
  constructor(private db: Pool) {}

  private async rows() {
    await loadLines(this.db);
    this.db = new Pool();
  }

  async run() {
    const client = await this.db.connect();
    await this.rows();
    client.release();
  }

  // The right side runs before the write.
  async rebuild() {
    const client = await this.db.connect();
    this.db = await replacement(this.db);
    client.release();
  }

  async copiedAfter() {
    this.db = new Pool();
    const same = this.db;
    const client = await this.db.connect();
    await same.query("SELECT 1");
    client.release();
  }
}

async function replacement(old: Pool) {
  await old.query("SELECT 1");
  return new Pool();
}
