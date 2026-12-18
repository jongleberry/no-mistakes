export { QueryExecutor } from 'foreign-types'
interface PoolClient { query(sql: string): void }
interface Logger { query(sql: string): void }
export type { PoolClient as Real, Logger as Pool }
