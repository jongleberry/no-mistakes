import sql from 'sql-template-strings'
import type { TransactionQuery } from '@example/db'

declare function forward(run: TransactionQuery): void

export async function save(
  entry: { query: TransactionQuery } & (
    | { mode: 'in' | 'out'; ref: string | null; flag?: never }
    | { ref: string; label: string; flag?: never }
    | { ref?: never; flag?: string }
  ),
  account: string,
  token: string | null,
  stream: string,
) {
  const flag = 'flag' in entry ? entry.flag : null
  const key = 'flag' in entry ? token : 'label' in entry ? entry.label : null
  const { ref } = entry
  const { rows } = await entry.query<{ account_id: string; id: string }>(sql`
    /* save receipt */
    INSERT INTO receipts (account_id, kind, ref_id, source, token)
    VALUES (${account}::uuid, ${flag ? 'p' : 'q'}, ${ref ?? null}::uuid, 'web',
      COALESCE(${key}::text, 'p:' || ${stream}::text || COALESCE((
        SELECT id::text FROM history WHERE stream = ${stream} AND kind <> 'r' ORDER BY id DESC LIMIT 1
      ), 'initial')))
    ON CONFLICT DO NOTHING RETURNING account_id, id
  `)
  forward(entry.query)
  return rows
}

export function direct(entry: { query: TransactionQuery } & Channel) {
  const flag = 'flag' in entry ? entry.flag : null
  entry.query(sql`INSERT INTO receipts (kind) VALUES (${flag ? 'p' : 'q'}) ON CONFLICT DO NOTHING RETURNING id`)
  entry.query(sql`SELECT id FROM receipts FOR UPDATE`) // LOCK
}

export function single(entry: { query: TransactionQuery } & { ref: string }) {
  const { ref } = entry
  entry.query(sql`INSERT INTO receipts (ref_id) VALUES (${ref}) ON CONFLICT DO NOTHING RETURNING id`)
  entry.query(sql`SELECT id FROM receipts FOR UPDATE`) // LOCK
}

type Channel = { ref: string } | { ref?: never; flag: string } | { ref: null; label: string }

export function named(entry: { query: TransactionQuery } & Channel) {
  const { ref } = entry
  entry.query(sql`INSERT INTO receipts (ref_id) VALUES (${ref ?? null}) ON CONFLICT DO NOTHING`)
  entry.query(sql`SELECT id FROM receipts FOR UPDATE`) // LOCK
}

export function split({ query, ...data }: { query: TransactionQuery } & (
  { ref: string } | { ref?: never; flag: string } | { ref: null; label: string }
)) {
  query(sql`INSERT INTO receipts (ref_id) VALUES (${data.ref ? data.ref : null}) ON CONFLICT DO NOTHING RETURNING id`)
  query(sql`SELECT id FROM receipts FOR UPDATE`) // LOCK
}

export function splitNamed({ query: run }: { query: TransactionQuery } & Channel) {
  run(sql`SELECT id FROM receipts FOR UPDATE`) // LOCK
}

export function conflict({ query }: { query: TransactionQuery } & (
  { ref: string } | { query: (text: unknown) => void }
)) {
  query(sql`SELECT id FROM receipts FOR UPDATE`) // GAP
}

export function shadow<Channel>({ query }: { query: TransactionQuery } & Channel) {
  query(sql`SELECT id FROM receipts FOR UPDATE`) // GAP
}

export function unknown({ query }: { query: TransactionQuery } & ({ ref: string } | unknown)) {
  query(sql`SELECT id FROM receipts FOR UPDATE`) // GAP
}

export function shadowExecutor<TransactionQuery>({ query }: { query: TransactionQuery } & Channel) {
  query(sql`SELECT id FROM receipts FOR UPDATE`) // GAP
}

type Overlap = { ref: string } | { query?: unknown }
export function overlap({ query }: { query: TransactionQuery } & Overlap) {
  query(sql`SELECT id FROM receipts FOR UPDATE`) // GAP
}

export function ambiguous({ query }: { query: TransactionQuery | ((value: unknown) => void) } & Channel) {
  query(sql`SELECT id FROM receipts FOR UPDATE`) // GAP
}
