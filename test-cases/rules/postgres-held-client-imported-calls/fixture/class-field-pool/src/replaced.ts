// Each `rows` here may put a new pool in the field before it queries, so the pool that
// `run` holds is not the one queried. `direct` shows that the class is judged.
import { Pool } from "pg";

export class Reset {
  private db?: Pool;
  private stale = true;

  private rows() {
    this.db = new Pool();
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows();
    client.release();
  }

  async direct() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1"); // reported
    client.release();
  }
}

export class ReplaceFilled {
  private db?: Pool;
  private stale = true;

  private rows() {
    if (this.db) this.db = new Pool();
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows();
    client.release();
  }

  async direct() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1"); // reported
    client.release();
  }
}

export class OtherTest {
  private db?: Pool;
  private stale = true;

  private rows() {
    if (!this.stale) this.db = new Pool();
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows();
    client.release();
  }

  async direct() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1"); // reported
    client.release();
  }
}

export class ElseBranch {
  private db?: Pool;
  private stale = true;

  private rows() {
    if (!this.db) {
      this.stale = false;
    } else {
      this.db = new Pool();
    }
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows();
    client.release();
  }

  async direct() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1"); // reported
    client.release();
  }
}

export class AndAssign {
  private db?: Pool;
  private stale = true;

  private rows() {
    this.db &&= new Pool();
    return this.db.query("SELECT 1");
  }

  async run() {
    const client = await this.db.connect();
    await this.rows();
    client.release();
  }

  async direct() {
    const client = await this.db.connect();
    await this.db.query("SELECT 1"); // reported
    client.release();
  }
}
