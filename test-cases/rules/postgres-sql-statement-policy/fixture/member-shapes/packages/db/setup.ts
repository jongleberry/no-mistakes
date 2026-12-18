import type { Client } from './index'
export declare class Pool {
  constructor(options: object)
  connect(): Promise<Client>
  query(sql: string): unknown
}
export type AdminPool = Client
