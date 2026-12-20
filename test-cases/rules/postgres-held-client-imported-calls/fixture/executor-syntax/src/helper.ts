export async function lookup(pool) {
  return pool.unsafe("SELECT 1");
}
