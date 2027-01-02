export type QueryExecutor = (sql: string, params?: unknown[]) => Promise<unknown>
export declare function withTransaction<T>(
  fn: (query: QueryExecutor) => Promise<T>,
): Promise<T>
