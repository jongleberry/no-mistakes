import { query } from '@example/db'
import sql from 'sql-template-strings'
import { part } from './parts.mjs'
const b = sql`SELECT id FROM books`
b.append(part)
query(b)

import { bare } from './parts.mjs'
query(sql`SELECT id FROM books`.append(' ').append(bare))
// lock-reason: prevents: stale read; writer: refund worker
query(sql`SELECT id FROM books`.append(bare))
query(sql`SELECT id FROM books`.append(' ').append(part))
