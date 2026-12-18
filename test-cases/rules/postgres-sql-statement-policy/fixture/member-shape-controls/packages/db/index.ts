export interface Client { query(sql: string): unknown }
export interface QueryExecutor { (sql: string): unknown }
export declare function mixed<T>(key: T, run: (arg: T) => void): void
export declare function mixed(key: number, run: (arg: Client) => void): void
