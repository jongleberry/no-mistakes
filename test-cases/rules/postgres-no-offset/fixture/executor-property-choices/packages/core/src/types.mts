export interface QueryExecutor {
  (input: string, values?: unknown, options?: QueryOptions): Promise<unknown>
}

export type TransactionQuery = QueryExecutor & {
  commit(): Promise<void>
}

export interface QueryOptions {
  query?: QueryExecutor
  readOnly?: boolean
}

export type OpaqueOptions = any
