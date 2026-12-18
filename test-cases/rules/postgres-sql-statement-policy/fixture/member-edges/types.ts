import type { PoolClient as Client } from 'pg'
export type Connection = Client
export interface Context { db: Connection }
export type { Client as Named }
