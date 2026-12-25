import { beginHeld } from "@acme/db";

export async function accepted() {
  const transaction = await beginHeld();
  // no-mistakes-disable-next-line postgres-explain-write-rollback
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
}
