import { notify } from "@example/notifier";
import { Queue } from "bullmq";
import type { PoolClient } from "pg";
import { pool } from "./db";

const queue = new Queue("notifications");

async function notifyAndRelease(client: PoolClient) {
  await notify();
  client.release();
  await queue.add("sent", {});
  await fetch("https://example.invalid/notification-log");
}

export async function run() {
  const client = await pool.connect();
  await notifyAndRelease(client);
}
