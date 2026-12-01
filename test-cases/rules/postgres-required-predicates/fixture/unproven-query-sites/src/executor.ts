export interface QueryExecutor {
  query(text: string): unknown;
}
