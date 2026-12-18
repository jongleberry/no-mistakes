export interface Client { query(sql: string): unknown }
interface QueryExecutor { (sql: string): unknown }
export declare function mixed<T>(key: T, run: (arg: T) => void): void
export declare function mixed(key: number, run: (arg: Client) => void): void
export declare function QueryExecutor(): void
export declare function withLogger(run: (logger: { query: QueryExecutor }) => void): void
export type WithTransaction = (run: (client: Client) => void) => void
export declare const WithTransaction: WithTransaction
