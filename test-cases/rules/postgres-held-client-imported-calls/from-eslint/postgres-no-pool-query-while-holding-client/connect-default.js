import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  pool.connect((error, client, done, pending = pool.query("select 1")) => {
    void pending;
    done();
  });
}
