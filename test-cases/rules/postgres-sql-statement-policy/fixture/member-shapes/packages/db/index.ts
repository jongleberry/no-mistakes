export type { AdminPool as Pool } from './setup'
export interface Client { query(sql: string): unknown }
export interface Transaction { client: Client; [Symbol.asyncDispose](): Promise<void> }
export interface QueryExecutor { <R>(sql: string): R; client: Client }
export declare function withTransactionForTest(run: (query: QueryExecutor) => Promise<void>): Promise<void>
export declare function makeBegin(options: object): () => Promise<Transaction>
export declare function begin(): Promise<Transaction>
export declare function beginAny(): Promise<any>
