import type { PoolClient as Client } from 'pg'
export type PoolClient = Client
export type Connection = Client
export type { PoolClient as Direct } from 'pg'
