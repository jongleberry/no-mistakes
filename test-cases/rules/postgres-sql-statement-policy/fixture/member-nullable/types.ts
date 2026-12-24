import type { PoolClient } from 'pg'
export type MaybeClient = PoolClient | null
export type Nothing = null | undefined
export interface Cache { query(key: string): string }
export interface Source { acquire(): Promise<PoolClient | undefined> }
export interface Plain { acquire(): Promise<PoolClient> }
