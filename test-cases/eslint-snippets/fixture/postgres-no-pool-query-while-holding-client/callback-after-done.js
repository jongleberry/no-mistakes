import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export function loadOrder(id) {
  pool.connect((error, client, done) => {
    client.query("select id from orders where id = $1", [id]);
    done();
    pool.query("select id from orders where id = $1", [id]);
  });
}
