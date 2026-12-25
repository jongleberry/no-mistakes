// A write that only fills an empty field never replaces a held pool. Any other write
// in a callee may: the query after it uses a new pool.
import { Pool } from "pg";

export class NotEmpty {
  private db?: Pool;

  private rows() {
    if (!this.db) this.db = new Pool();
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows(); // reported
    client.release();
  }
}

export class NullishAssign {
  private db?: Pool;

  private rows() {
    this.db ??= new Pool();
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows(); // reported
    client.release();
  }
}

export class OrAssign {
  private db?: Pool;

  private rows() {
    this.db ||= new Pool();
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows(); // reported
    client.release();
  }
}

export class LooseNull {
  private db?: Pool;

  private rows() {
    if (this.db == null) {
      this.db = new Pool();
    }
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows(); // reported
    client.release();
  }
}

export class StrictNull {
  private db?: Pool;

  private rows() {
    if (null === this.db) this.db = new Pool();
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows(); // reported
    client.release();
  }
}

export class StrictUndefined {
  private db?: Pool;

  private rows() {
    if (this.db === undefined) this.db = new Pool();
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows(); // reported
    client.release();
  }
}

export class PrivateField {
  #db?: Pool;

  private rows() {
    if (!this.#db) this.#db = new Pool();
    return this.#db.query("SELECT 1");
  }

  async run() {
    const client = await this.#db.connect();
    await this.rows(); // reported
    client.release();
  }
}

export class AndTest {
  private db?: Pool;
  private ready = true;

  private rows() {
    if (!this.db && this.ready) this.db = new Pool();
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows(); // reported
    client.release();
  }
}

export class Chain {
  private db?: Pool;

  private open() {
    this.db ??= new Pool();
  }

  private rows() {
    this.open();
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows(); // reported
    client.release();
  }
}

export class InTheMethod {
  private db?: Pool;

  async run() {
    const client = await this.db.connect();
    this.db ??= new Pool();
    await this.db.query("SELECT 1"); // reported
    client.release();
  }
}
