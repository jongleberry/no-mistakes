import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function sendNotification() {
  return await fetch("https://example.invalid/notify");
}

async function notifyOrder(kind) {
  switch (kind) {
    case "new":
      let pending;
      pending = sendNotification();
      await pending;
      break;
    default:
      break;
  }
}

export async function publishOrder(kind) {
  const client = await pool.connect();
  try {
    await notifyOrder(kind);
  } finally {
    client.release();
  }
}
