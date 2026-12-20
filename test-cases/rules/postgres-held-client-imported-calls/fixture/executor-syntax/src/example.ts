import { SQL } from "@example/driver";
import { lookup } from "./helper";

const db = new SQL(url);
const other = new SQL(url);
export async function example() {
  const client = await db.reserve();
  try {
    await lookup(db);
    await lookup(other);
  } finally {
    client.release();
  }
  await lookup(db);
  await db.begin(async (tx) => {
    await lookup(db);
    await lookup(tx);
  });
  await Runtime.sql.begin(async () => {
    await lookup(Runtime.sql);
  });
}
