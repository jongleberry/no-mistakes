import { Overloaded } from '@workspace/db'
import { Pool } from 'pg'
import type { Loose, Generic, Either, Opaque, QueryExecutor } from '@workspace/db'
import type { Missing } from 'not-installed'
export function loose(q: Loose) { q.client.query('TRUNCATE gap_any_member') }
export function generic(q: Generic<number>) { q.client.query('TRUNCATE gap_generic_alias') }
export function either(q: Either) { q.client.query('TRUNCATE gap_union_member') }
export function opaque(q: Opaque) { q.client.query('TRUNCATE gap_no_member') }
export function missing(q: Missing) { q.query('TRUNCATE gap_unresolved_package') }
export function literal(input: { query: QueryExecutor }) { input.query('TRUNCATE gap_property_not_callable') }
export async function unawaited() {
  const client = new Pool().connect()
  client.query('TRUNCATE gap_unawaited')
}
export async function overloaded() {
  const client = await new Overloaded().connect()
  await client.query('TRUNCATE gap_overloaded')
}
