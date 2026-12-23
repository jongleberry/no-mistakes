import { beginHeld } from "@acme/db";

export const transaction = await beginHeld();
try {
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
} finally {
  await transaction.rollback();
}

const listed = await beginHeld();
try {
  await listed("EXPLAIN ANALYZE DELETE FROM users");
} finally {
  await listed.rollback();
}
export { listed };
