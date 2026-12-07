import type { Pool } from "pg";

export async function withTransaction<T>(
  _pool: Pool,
  fn: () => Promise<T>,
): Promise<T> {
  return fn();
}
