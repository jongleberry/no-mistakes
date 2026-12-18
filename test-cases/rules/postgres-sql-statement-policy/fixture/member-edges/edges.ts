import type { PoolClient } from 'pg'
import type { Link } from './barrel'
import type { Named, Absent } from './types'
type Choice = (Link | Named)
export function choice(c: Choice) { c.query('TRUNCATE choices') }
export function absent(c: Absent) { c.query('TRUNCATE absent') }
export function shadow<PoolClient>(c: PoolClient) { c.query('TRUNCATE shadow') }
export function bad(c: { db: PoolClient | unknown }) { c.db.query('TRUNCATE bad') }
export function noField(c: { other: PoolClient }) { c.db.query('TRUNCATE missing') }
export function generic(c: Box<PoolClient>) { c.query('TRUNCATE generic') }
export function wrong(c: PoolClient) { c.other.query('TRUNCATE other') }
