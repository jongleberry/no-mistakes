import { Logger } from "@example/logger";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const logger = new Logger();

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    await logger.write(id);
  } finally {
    client.release();
  }
}
