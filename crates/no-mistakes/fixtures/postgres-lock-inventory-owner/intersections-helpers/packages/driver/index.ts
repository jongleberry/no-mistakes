export type TransactionQuery = <T>(sql: unknown) => Promise<{ rows: T[] }>
export type QueryOptions = { query?: TransactionQuery }
export declare const write: TransactionQuery
