import { write } from 'quill'
import type { Parcel, Pen } from 'quill/types'
import sql from 'sql-template-strings'
import { requireParcel } from './checks'

export async function stamp(box: Parcel & { query: Pen }) {
  requireParcel(box)
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}
