import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const ops = {
  borrow() {
    return pool.connect((err, _client, done) => {
      if (!err) done();
    });
  },
};

export async function loadOrder() {
  const registration = await ops.borrow();
  await pool.query("select 1");
  return registration;
}
