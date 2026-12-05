import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

class Base {}

export async function loadOrder() {
  const client = await pool.connect();
  class Queries extends (
    class {
      static {
        throw new Error("stop");
      }
    },
    Base
  ) {
    static result = pool.query("select 1");
  }
  void Queries;
  client.release();
}

export async function abortKey() {
  const client = await pool.connect();
  class Queries {
    [class {
      static {
        throw new Error("stop");
      }
    }]() {}
    static result = pool.query("select 1");
  }
  void Queries;
  client.release();
}
