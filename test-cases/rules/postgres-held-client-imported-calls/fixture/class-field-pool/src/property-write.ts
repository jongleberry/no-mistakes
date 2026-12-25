import { Pool } from "pg";

// A write to a property of the pool is no write of the field.
export class PropertyWrite {
  private db = new Pool();

  private configure() {
    this.db.options.max = 1;
  }

  async run() {
    const client = await this.db.connect();
    this.configure();
    this.db.options.max = 2;
    await this.db.query("SELECT 1");
    client.release();
  }
}
