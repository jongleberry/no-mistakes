import { query, sql } from '@example/db'

export async function readPartitions() {
  await query(sql`SELECT id FROM unrelated`)
  await query(sql`SELECT id FROM renamed`)
  await query(sql`SELECT id FROM handled`)
  await query(sql`SELECT id FROM replaced`)
  await query(sql`SELECT id FROM moved`)
  await query(sql`SELECT id FROM maybe_moved`)
  await query(sql`SELECT id FROM sole_default`)
  await query(sql`SELECT id FROM escape_moved`)
}
