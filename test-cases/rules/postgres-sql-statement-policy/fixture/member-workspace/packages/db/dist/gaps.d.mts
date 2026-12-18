import type { PoolClient } from 'pg'
export type Loose = { client: PoolClient } & any
export type Generic<T> = T & { client: PoolClient }
export type Either = { client: PoolClient } | { other: string }
export type Opaque = { note: string }
export declare class Overloaded {
  connect(): Promise<PoolClient>
  connect(done: () => void): void
}
