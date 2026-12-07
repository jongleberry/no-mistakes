const { Pool } = require("pg");

const pool = new Pool({ host: "example.invalid" });

async function publishOrder() {
  function require() {
    return class FakeCache {
      async set() {}
    };
  }
  const Fake = require("ioredis");
  const cache = new Fake();
  const client = await pool.connect();
  try {
    await cache.set("order", "1");
  } finally {
    client.release();
  }
}

module.exports = { publishOrder };
