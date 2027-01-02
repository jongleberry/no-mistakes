export type TransactionQuery = (sql: string) => Promise<unknown>
export declare function write(sql: string): Promise<unknown>
export declare function writeCache(key: string): Promise<unknown>
