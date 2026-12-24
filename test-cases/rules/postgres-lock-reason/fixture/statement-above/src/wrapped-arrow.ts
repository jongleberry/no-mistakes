import { query } from '@app/db'
import sql from 'sql-template-strings'

type Claim = (id: string) => Promise<unknown>

// lock-reason: prevents: double refund; writer: refund worker
export const claim = async (id: string) =>
  await query(sql`
    SELECT id FROM refunds WHERE id = ${id} FOR UPDATE`)

// lock-reason: prevents: double refund; writer: refund worker
export const claimLater = (id: string) =>
  () =>
    query(sql`
      SELECT id FROM refunds WHERE id = ${id} FOR UPDATE`)

// lock-reason: prevents: double refund; writer: refund worker
export const typed = ((id) =>
  query(sql`
    SELECT id FROM refunds WHERE id = ${id} FOR UPDATE`)) satisfies Claim

export class Refunds {
  // lock-reason: prevents: double refund; writer: refund worker
  claim = (id: string) =>
    query(sql`
      SELECT id FROM refunds WHERE id = ${id} FOR UPDATE`)
}

export function claimer(id: string) {
  // lock-reason: prevents: double refund; writer: refund worker
  return () =>
    query(sql`
      SELECT id FROM refunds WHERE id = ${id} FOR UPDATE`)
}

export const claims: { byId?: Claim } = {}
// lock-reason: prevents: double refund; writer: refund worker
claims.byId = (id) =>
  query(sql`
    SELECT id FROM refunds WHERE id = ${id} FOR UPDATE`)

// lock-reason: prevents: double refund; writer: refund worker
export default async (id: string) =>
  query(sql`
    SELECT id FROM refunds WHERE id = ${id} FOR UPDATE`)
