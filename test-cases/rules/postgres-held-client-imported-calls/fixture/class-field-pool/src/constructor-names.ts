// Inside the constructor, `pool` and `opts` are its own names, not the module's. The
// field is known only by its type, so the module pool is a different pool.
import { Pool } from "pg";
import { pool } from "./db";
import * as opts from "./db";

declare function make(): Pool;

export class Destructured {
  private db: Pool;
  constructor({ pool }: { pool: Pool }) {
    this.db = pool;
  }

  async moduleQuery() {
    const client = await this.db.connect();
    await pool.query("SELECT 1");
    client.release();
  }

  async reverse() {
    const client = await pool.connect();
    await this.db.query("SELECT 1");
    client.release();
  }

  async ownQuery() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1"); // reported
    client.release();
  }
}

export class ConstructorLocal {
  private db: Pool;
  constructor() {
    const pool = make();
    this.db = pool;
  }

  async moduleQuery() {
    const client = await this.db.connect();
    await pool.query("SELECT 1");
    client.release();
  }

  async reverse() {
    const client = await pool.connect();
    await this.db.query("SELECT 1");
    client.release();
  }

  async ownQuery() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1"); // reported
    client.release();
  }
}

export class ParameterMember {
  private db: Pool;
  constructor(opts: { pool: Pool }) {
    this.db = opts.pool;
  }

  async moduleQuery() {
    const client = await this.db.connect();
    await pool.query("SELECT 1");
    client.release();
  }

  async reverse() {
    const client = await pool.connect();
    await this.db.query("SELECT 1");
    client.release();
  }

  async ownQuery() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1"); // reported
    client.release();
  }
}

export class BlockLocal {
  private db: Pool;
  constructor() {
    if (Math.random() > 0) {
      const pool = make();
      this.db = pool;
    }
  }

  async moduleQuery() {
    const client = await this.db.connect();
    await pool.query("SELECT 1");
    client.release();
  }

  async reverse() {
    const client = await pool.connect();
    await this.db.query("SELECT 1");
    client.release();
  }

  async ownQuery() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1"); // reported
    client.release();
  }
}

export class ArrowParameter {
  private db: Pool;
  constructor() {
    [make()].forEach((pool: Pool) => {
      this.db = pool;
    });
  }

  async moduleQuery() {
    const client = await this.db.connect();
    await pool.query("SELECT 1");
    client.release();
  }

  async reverse() {
    const client = await pool.connect();
    await this.db.query("SELECT 1");
    client.release();
  }

  async ownQuery() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1"); // reported
    client.release();
  }
}

export class ShadowedParameter {
  private db: Pool;
  constructor(opts: Pool) {
    [opts].forEach((opts) => {
      this.db = opts;
    });
  }

  async moduleQuery() {
    const client = await this.db.connect();
    await pool.query("SELECT 1");
    client.release();
  }

  async reverse() {
    const client = await pool.connect();
    await this.db.query("SELECT 1");
    client.release();
  }

  async ownQuery() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1"); // reported
    client.release();
  }
}
