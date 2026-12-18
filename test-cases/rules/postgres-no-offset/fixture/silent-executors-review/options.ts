import type { TransactionQuery } from '@db/psql'
export interface Options { query?: TransactionQuery }
export interface Nested { client: Options }
