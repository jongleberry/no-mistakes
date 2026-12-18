import type { PoolClient } from 'pg'
export interface Context { db: PoolClient }
export function excluded(c: PoolClient) { c.query('TRUNCATE excluded') }
