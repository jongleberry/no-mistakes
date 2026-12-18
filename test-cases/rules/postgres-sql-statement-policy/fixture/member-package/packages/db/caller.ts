import type { Client, Transaction } from './executors'
import type { Client as Foreign } from '../../outside'
export function inside(c: Client | Transaction) { c.query('TRUNCATE inside_db') }
export function mixed(c: Foreign | Transaction) { c.query('TRUNCATE foreign_first') }
export function reverse(c: Transaction | Foreign) { c.query('TRUNCATE foreign_last') }
export function property(c: { db: Client }) { c.db.query('TRUNCATE nested_client') }
export function wrapped(c: Client) { c.db.query('TRUNCATE nested_transaction') }
export function search(c: Client) { c.search.query('TRUNCATE unrelated_search') }
