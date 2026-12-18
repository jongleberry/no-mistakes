import type { Transaction as Tx } from '@example/db/transaction'
export interface Client { db: Tx; search: Search; query(text: string): unknown }
interface Search { query(text: string): unknown }
export interface Transaction { query(text: string): unknown }
