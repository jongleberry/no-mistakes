export type { AdminPool as Pool } from './setup'
export interface Client { query(sql: string): unknown }
export interface QueryExecutor { <R>(sql: string): R; client: Client }
export declare function withTransactionForTest(run: (query: QueryExecutor) => Promise<void>): Promise<void>
export declare function makeBegin(options: object): () => Promise<{ client: Client }>
