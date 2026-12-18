export interface Client<Row = unknown> { query(sql: string): Row }
