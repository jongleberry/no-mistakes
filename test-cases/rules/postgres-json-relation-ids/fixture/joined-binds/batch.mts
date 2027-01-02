import { query } from '@example/db'

export function store(items: unknown[]) {
  const args: unknown[] = []
  const rows: string[] = []
  for (const item of items) {
    args.push(item)
    rows.push(`($${args.length}::jsonb)`)
  }
  return query(`INSERT INTO boxes (info) VALUES ${rows.join(', ')} ON CONFLICT DO NOTHING`, args)
}

export async function insertPairs(items: unknown[]) {
  const args: unknown[] = []
  const rows: string[] = []
  for (const item of items) {
    args.push(item)
    const base = args.length - 1
    rows.push(`($${base + 1}::integer, 'new')`)
  }
  await query(`INSERT INTO boxes (id, info)
    SELECT src.k, CASE WHEN src.tag IS NOT NULL THEN '{}'::jsonb ELSE NULL END
    FROM (VALUES ${rows.join(',')}) AS src(k, tag) ON CONFLICT (id) DO NOTHING`, args)
  await query(`INSERT INTO boxes (id, info)
    SELECT k, $1::jsonb FROM (VALUES ${rows.join(',')}) AS src(k, tag)`, args)
}
