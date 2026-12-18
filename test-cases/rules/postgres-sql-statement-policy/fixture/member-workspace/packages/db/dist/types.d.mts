import type { PoolClient } from 'pg'
export interface TransactionQuery { query(text: string): unknown }
export type Transaction = TransactionQuery & AsyncDisposable & { client: PoolClient }
export interface QueryExecutor { query<R>(sql: string, values?: unknown[]): Promise<R> }
