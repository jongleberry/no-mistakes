const Redis = require("ioredis");
const { Pool } = require("pg");

const pool = new Pool({ host: "example.invalid" });
const cache = new Redis("redis://example.invalid");

async function publishOrder() {
  const client = await pool.connect();
  try {
    await cache.set("order", "1");
  } finally {
    client.release();
  }
}

module.exports = { publishOrder };
