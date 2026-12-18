export interface QueryExecutor { (sql: string): unknown }
export interface Remote { query(sql: string): void }
