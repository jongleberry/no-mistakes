import { query } from 'db'

declare function touch(value: string[]): void

export function ambiguous(input: string, flag: boolean) {
  const rows: string[] = []
  const alias = rows
  touch(alias)
  rows.push(`(1)`)
  const head = `WITH t AS (VALUES ${rows.join(',')})`
  query(`${head} SELECT * FROM t`)

  const unsafe: string[] = []
  unsafe.push(`(${input})`)
  const injected = `WITH t AS (VALUES ${unsafe.join(',')})`
  query(`${injected} SELECT * FROM t`)

  const safe: string[] = []
  safe.push(`(2)`)
  const prefix = `WITH t AS (VALUES ${safe.join(',')})`
  query(`${prefix} SELECT * FROM t; ${input}`)
  query(`${flag ? prefix : input} SELECT 1`)
  let changed = prefix
  changed = input
  query(`${changed} SELECT 1`)
  const optional = `WITH t AS (VALUES ${safe.join?.(',')})`
  query(`${optional} SELECT 1`)
  function inner(prefix: string) {
    query(`${prefix} SELECT 1`)
  }
  inner(input)
  query('EXPLAIN ANALYZE DELETE FROM trees')
}

export function numbered(items: number[]) {
  const parts: string[] = []
  const args: number[] = []
  for (const item of items) {
    args.push(item, item)
    const offset = args.length - 1
    parts.push(`($${offset}, $${offset + 1})`)
  }
  const head = `WITH t AS (VALUES ${parts.join(',')})`
  query(`${head} SELECT * FROM t LIMIT $${args.length + 1}`, [...args, 1])
  query(`${head} SELECT * FROM t LIMIT ${items.length}`)
  query(`${head} SELECT * FROM t; EXPLAIN ANALYZE DELETE FROM trees`)
}

export function mixed(items: string[], other: string) {
  const rows: string[] = []
  for (const item of items) rows.push(`(1); ${item}`)
  const head = `WITH t AS (VALUES ${rows.join(',')})`
  query(`${head} SELECT 1`)
  const more: string[] = []
  for (const item of items) more.push(item)
  const open = `WITH t AS (VALUES ${more.join(',')})`
  query(`${open} SELECT 1`)
  const parts: string[] = []
  parts.push(`(2)`)
  const split = `WITH t AS (VALUES ${parts.join(';')})`
  query(`${split} SELECT 1`)
  const bad = `WITH t AS (VALUES ${parts.join(',')})`
  query(`${bad} SELECT ${other}`)
}
