import type { TransactionQuery } from 'db'
import type { Provider as Source, Loose, Moving } from './providers.mts'
import type { Provider } from './barrel.mts'
export const aliasedImport = (query: TransactionQuery, p: Source, flag: boolean) => query(flag ? `SELECT id FROM ${p}_a` : `SELECT id FROM ${p}_b`)
export const oneReExport = (query: TransactionQuery, p: Provider, flag: boolean) => query(!flag ? `SELECT id FROM ${p}_a` : `SELECT id FROM ${p}_b`)
export const oneFixedArm = (query: TransactionQuery, p: Source, flag: boolean) => query(flag ? `SELECT id FROM ${p}_a` : `SELECT id FROM fixed`)
export const testReadsHoleUnproven = (query: TransactionQuery, p: Source) => query(p ? `SELECT id FROM ${p}_a` : `SELECT id FROM ${p}_b`)
export const comparisonUnproven = (query: TransactionQuery, p: Source) => query(p === 'a' ? `SELECT id FROM ${p}_a` : `SELECT id FROM ${p}_b`)
export const stringArmUnproven = (query: TransactionQuery, p: Source, flag: boolean) => query(flag ? `SELECT id FROM ${p}_a` : 'SELECT id FROM fixed')
export const openArmUnproven = (query: TransactionQuery, p: Source, t: string, flag: boolean) => query(flag ? `SELECT id FROM ${p}_a` : `SELECT id FROM ${t}`)
export const widenedUnproven = (query: TransactionQuery, p: Loose, flag: boolean) => query(flag ? `SELECT id FROM ${p}_a` : `SELECT id FROM ${p}_b`)
export const letTupleUnproven = (query: TransactionQuery, p: Moving, flag: boolean) => query(flag ? `SELECT id FROM ${p}_a` : `SELECT id FROM ${p}_b`)
