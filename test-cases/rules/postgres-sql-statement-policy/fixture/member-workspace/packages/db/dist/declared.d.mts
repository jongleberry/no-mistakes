import type { PoolClient } from 'pg'
export * from './index.mjs'
export interface Base { connect(): Promise<PoolClient> }
export interface Derived extends Base {}
export type Both = Base & { note: string }
export type Mixed = Base & any
export type Prop = { connect: PoolClient }
export type Bare = { note: string }
export declare class Holder {
  client: PoolClient
  static make(): Holder
  get size(): number
}
export declare class Sloppy { open() }
export declare class Pair { first: Promise<string, string> }
