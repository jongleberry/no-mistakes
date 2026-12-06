import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function run() {
  const client = await pool.connect();
  try {
    let pending = fetch("https://example.invalid/before-overwrite");
    await pending;
    pending = Promise.resolve();

    let looped = fetch("https://example.invalid/in-loop");
    for (let i = 0; i < 1; i += 1) {
      await looped;
      looped = Promise.resolve();
    }
  } finally {
    client.release();
  }
}
