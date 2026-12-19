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
export type Anything = any
export type Boxed = { client: PoolClient } & Anything
export interface Split { connect(): Promise<PoolClient> }
export interface Split { connect(done: () => void): void }
export type Twice = Base & { connect(done: () => void): void }
export interface Factory { make<PoolClient>(): PoolClient }
export type Callable = { client: PoolClient } & (() => void)
export type LooseBase = Base & any
export type Outer = LooseBase & { client: PoolClient }
