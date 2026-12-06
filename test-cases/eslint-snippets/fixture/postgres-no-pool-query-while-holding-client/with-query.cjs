const { Pool } = require("pg");

const pool = new Pool({ host: "example.invalid" });

async function loadOrder() {
  const client = await pool.connect();
  with ((pool.query("select 1"), {})) {
    client.query("select 1");
  }
  client.release();
}

module.exports = { loadOrder };
