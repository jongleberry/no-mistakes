import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export function loadOrder() {
  pool.connect((_err, _client, done) => {
    const original = done;
    done = () => {};
    done();
    pool.query("select 1").finally(original);
  });
}
