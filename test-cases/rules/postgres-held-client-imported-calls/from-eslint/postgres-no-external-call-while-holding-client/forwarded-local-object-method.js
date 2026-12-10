import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

const sender = {
  async send(url) {
    await fetch(url);
  },
};

async function deliver(target, url) {
  await target.send(url);
}

export async function run() {
  const client = await pool.connect();
  try {
    await deliver(sender, "https://example.invalid/object-method");
  } finally {
    client.release();
  }
}
