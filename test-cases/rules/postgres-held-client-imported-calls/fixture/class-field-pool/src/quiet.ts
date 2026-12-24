import { Pool } from "pg";

export class Released {
  constructor(private readonly pool: Pool) {}

  async releasedFirst() {
    const client = await this.pool.connect();
    client.release();
    await this.pool.query("SELECT 1");
  }

  async onClient() {
    const client = await this.pool.connect();
    try {
      await client.query("SELECT 1");
    } finally {
      client.release();
    }
  }

  async otherInstance(other: Released) {
    const client = await this.pool.connect();
    try {
      await other.pool.query("SELECT 1");
      await other.count();
    } finally {
      client.release();
    }
  }

  count() {
    return this.pool.query("SELECT 1");
  }
}

export class TwoPools {
  private primary = new Pool();
  private replica = new Pool();

  async query() {
    const client = await this.primary.connect();
    try {
      await this.replica.query("SELECT 1");
    } finally {
      client.release();
    }
  }
}

export class NotTheInstance {
  private pool = new Pool();
  static pool: { connect(): Promise<{ release(): void }> };

  static async onTheClass(url: string) {
    const client = await this.pool.connect();
    try {
      await fetch(url);
    } finally {
      client.release();
    }
  }

  nested() {
    return async function (this: any, url: string) {
      const client = await this.pool.connect();
      try {
        await fetch(url);
      } finally {
        client.release();
      }
    };
  }

  literal() {
    return {
      async run(url: string) {
        const client = await this.pool.connect();
        try {
          await fetch(url);
        } finally {
          client.release();
        }
      },
    };
  }
}

export class SameNameOtherType {
  constructor(private readonly pool: { connect(): any; query(sql: string): any }) {}

  async query(url: string) {
    const client = await this.pool.connect();
    try {
      await fetch(url);
      await this.pool.query("SELECT 1");
    } finally {
      client.release();
    }
  }
}

export class Sub extends Released {
  declare pool2: { connect(): any };

  async other(url: string) {
    const client = await this.pool2.connect();
    try {
      await fetch(url);
    } finally {
      client.release();
    }
  }
}
