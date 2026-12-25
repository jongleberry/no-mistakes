import { Pool } from "pg";
import { pool } from "./db";
import { loadLines } from "./load";
import { withTransaction } from "./tx";

export class ParameterProperty {
  constructor(private readonly pool: Pool) {}

  async query() {
    const client = await this.pool.connect();
    try {
      await this.pool.query("SELECT 1");
    } finally {
      client.release();
    }
  }

  async aliased() {
    const same = this.pool;
    const client = await this.pool.connect();
    try {
      await same.query("SELECT 1");
    } finally {
      client.release();
    }
  }

  async passed() {
    const client = await this.pool.connect();
    try {
      await loadLines(this.pool);
    } finally {
      client.release();
    }
  }

  async throughMethod() {
    const client = await this.pool.connect();
    try {
      await this.count();
    } finally {
      client.release();
    }
  }

  private async count() {
    return this.pool.query("SELECT 1");
  }

  arrow = async () => {
    const client = await this.pool.connect();
    try {
      await this.pool.query("SELECT 1");
    } finally {
      client.release();
    }
  };

  async helperQuery() {
    await withTransaction(this.pool, async () => {
      await this.pool.query("SELECT 1");
    });
  }

  async helperFetch(url: string) {
    await withTransaction(this.pool, async () => {
      await fetch(url);
    });
  }
}

export class PrivateName {
  #pool: Pool;

  constructor(db: Pool) {
    this.#pool = db;
  }

  async query() {
    const client = await this.#pool.connect();
    try {
      await this.#pool.query("SELECT 1");
    } finally {
      client.release();
    }
  }
}

export class Initialized {
  private pool = new Pool();

  async query() {
    const client = await this.pool.connect();
    try {
      await this.pool.query("SELECT 1");
    } finally {
      client.release();
    }
  }
}

export class AssignedInConstructor {
  private pool;

  constructor() {
    this.pool = new Pool();
  }

  async query() {
    const client = await this.pool.connect();
    try {
      await this.pool.query("SELECT 1");
    } finally {
      client.release();
    }
  }
}

export class Annotated {
  pool!: Pool;

  async query() {
    const client = await this.pool.connect();
    try {
      await this.pool.query("SELECT 1");
    } finally {
      client.release();
    }
  }
}

export class ModulePool {
  private db = pool;

  async query() {
    const client = await this.db.connect();
    try {
      await pool.query("SELECT 1");
    } finally {
      client.release();
    }
  }
}

export class Lazy {
  private pool?: Pool;

  async query() {
    this.pool ??= new Pool();
    const client = await this.pool.connect();
    try {
      await this.pool.query("SELECT 1");
    } finally {
      client.release();
    }
  }
}

export class ReplacedWhileHeld {
  constructor(private pool: Pool) {}

  async swap(next: Pool, url: string) {
    const client = await this.pool.connect();
    try {
      this.pool = next;
      await fetch(url);
      await this.pool.query("SELECT 1");
    } finally {
      client.release();
    }
  }
}
