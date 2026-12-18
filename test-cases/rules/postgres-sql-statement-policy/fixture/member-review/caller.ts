import type { PoolClient, Connection, Direct } from './wrapper'
import type { Pool } from 'pg'
interface Base { db: Pool }
interface Derived extends Base { name: string }
interface Combined { db: Pool }
interface Combined { name: string }
export function same(c: PoolClient) { c.query('TRUNCATE same_name') }
export function alias(c: Connection) { c.query('TRUNCATE renamed') }
export function direct(c: Direct) { c.query('TRUNCATE direct_export') }
export function inherited(c: Derived) { c.db.query('TRUNCATE inherited') }
export function merged(c: Combined) { c.db.query('TRUNCATE merged') }
export function stub(c: { db: Pool }) {
  c.db.query = () => {}
  c.db.query('TRUNCATE local_stub')
}
export function external(c: { db: Connection }) {
  c.db.query = () => {}
  c.db.query('TRUNCATE imported_stub')
}
import type { Context } from './support'
export function scoped(c: Context) { c.db.query('TRUNCATE scoped') }
