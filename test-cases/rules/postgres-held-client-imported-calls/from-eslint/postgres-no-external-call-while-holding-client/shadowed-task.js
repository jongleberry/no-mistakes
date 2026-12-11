import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function invoke(task) {
  await task();
}

export async function publishOrder() {
  const client = await pool.connect();
  try {
    {
      const task = async () => {};
      await invoke(task);
    }
    {
      const task = async () => {
        await fetch("https://example.invalid/orders");
      };
      await invoke(task);
    }
  } finally {
    client.release();
  }
}
