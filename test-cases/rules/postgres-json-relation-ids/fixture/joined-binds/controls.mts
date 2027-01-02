import { query } from '@example/db'
import { unknown } from './missing.mjs'

export function changed(flag: boolean, input: string[]) {
  const rows: string[] = []
  for (const value of input) rows.push(`($1)`)
  if (flag) {
    const rows = unknown()
    query(`INSERT INTO boxes (info) VALUES ${rows.join(', ')}`)
  }
  query(`INSERT INTO boxes (info) VALUES ${flag ? rows.join(', ') : unknown()}`)
  query(`INSERT INTO boxes (info) VALUES ${rows.join(', ')} ON CONFLICT (id) DO UPDATE SET info = jsonb_build_object('ownerId', 7)`)
  query(`INSERT INTO boxes (info) VALUES ${rows.join(', ')}; EXPLAIN ANALYZE DELETE FROM boxes`)

  const copied: string[] = []
  const alias = copied
  alias.push(unknown())
  query(`INSERT INTO boxes (info) VALUES ${copied.join(', ')}`)

  let replaced: string[] = []
  replaced = unknown()
  query(`INSERT INTO boxes (info) VALUES ${replaced.join(', ')}`)

  const maybe: string[] = []
  for (const value of input) maybe.push?.(`($1)`)
  query(`INSERT INTO boxes (info) VALUES ${maybe.join?.(', ')}`)

  const mixed: string[] = []
  for (const value of input) {
    mixed.push(`($1)`)
    if (flag) mixed.push(unknown())
  }
  query(`INSERT INTO boxes (info) VALUES ${mixed.join(', ')}`)
  query("INSERT INTO boxes (info) VALUES (jsonb_build_object('ownerId', 7))")
  query('EXPLAIN ANALYZE DELETE FROM boxes')
}

export function uncertain(input: string[], n: number) {
  const rows: string[] = []
  for (const value of input) rows.push(`($1)`)
  query(`INSERT INTO boxes (info) SELECT jsonb_build_object('ownerId', n) FROM (VALUES ${rows.join(',')}) AS v(n)`)
  query(`INSERT INTO boxes (info) SELECT '{"ownerId":7}'::jsonb FROM (VALUES ${rows.join(',')}) AS v(n)`)
  query(`INSERT INTO boxes (info) VALUES ${rows.join(',')} ON CONFLICT`)
  query(`INSERT INTO boxes (info) VALUES ${rows.join(',')} RETURNING ${unknown()}`)

  const dynamic: string[] = []
  for (const value of input) dynamic.push(`($${n})`)
  query(`INSERT INTO boxes (info) VALUES ${dynamic.join(',')}`)

  const different: string[] = []
  for (const value of input) {
    different.push(`($1)`)
    different.push(`($2::text)`)
  }
  query(`INSERT INTO boxes (info) VALUES ${different.join(',')}`)

  const captured: string[] = []
  input.forEach(value => captured.push(`($1)`))
  query(`INSERT INTO boxes (info) VALUES ${captured.join(',')}`)

  const unsafe: string[] = []
  for (const value of input) unsafe.push(`(jsonb_build_object('ownerId', $1))`)
  query(`INSERT INTO boxes (info) VALUES ${unsafe.join(',')}`)

  query(`INSERT INTO boxes (id, info) SELECT src.k, extra.info FROM (VALUES ${rows.join(',')}) AS src(k) CROSS JOIN (SELECT '{"ownerId":7}'::jsonb AS info) AS extra`)
  // The parser also accepts LATERAL VIEW and stores it separately from joins.
  query(`INSERT INTO boxes (id, info) SELECT src.k, extra.info FROM (VALUES ${rows.join(',')}) AS src(k) LATERAL VIEW explode(ARRAY['{"ownerId":7}'::jsonb]) extra AS info`)
}

export async function forms(items: string[]) {
  const rows: string[] = []
  const args: string[] = []
  for (const item of items) {
    args.push(item)
    rows.push(`($${args.length}::jsonb)`)
  }
  await query(`INSERT INTO boxes (info) VALUES ${rows.join(',')}`, args)
  await query({ text: `INSERT INTO boxes (info) VALUES ${rows.join(',')}`, values: args })
  const text = `INSERT INTO boxes (info) VALUES ${rows.join(',')}`
  await query(text, args)
  await query({ text, values: args })

  let changed = `INSERT INTO boxes (info) VALUES ${rows.join(',')}`
  changed += unknown()
  await query(changed, args)
  await query({ text, values: args, ...unknown() })
}

export async function casts(items: string[]) {
  const rows: string[] = []
  const args: string[] = []
  for (const item of items) {
    args.push(item)
    rows.push(`($${args.length}::text)`)
  }
  await query(`INSERT INTO boxes (info) SELECT CAST(CASE WHEN v.x IS NULL THEN '{}' ELSE v.x END AS jsonb) FROM (VALUES ${rows.join(',')}) AS v(x)`, args)
  await query(`INSERT INTO boxes (info) SELECT (CASE WHEN v.x IS NULL THEN '{}' ELSE v.x END)::jsonb FROM (VALUES ${rows.join(',')}) AS v(x)`, args)
  await query(`INSERT INTO boxes (info) SELECT (CASE WHEN v.x IS NULL THEN '{"ownerId":7}' ELSE v.x END)::jsonb FROM (VALUES ${rows.join(',')}) AS v(x)`, args)
}
