import type { Client } from './client.mjs'
interface Storage { query(text: string): void }
export type { Storage as Logger }
export declare class DisposablePool {
  connect(): Promise<Client>
  [Symbol.dispose](): void
}
export declare function makeSync(): () => Client
export type { Client } from './client.mjs'
