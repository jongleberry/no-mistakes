import { write } from 'quill'
import type { Parcel, Pen } from 'quill/types'
import sql from 'sql-template-strings'
import { Problem as Error } from 'opaque-kit'

function construct(value: any) {
  throw new value()
}

function shadow(value: unknown) {
  if (!value) throw new Error()
}

export async function constructed(box: Parcel & { query: Pen }) {
  try { construct(box) } catch {}
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}

export async function shadowedError(box: Parcel & { query: Pen }) {
  shadow(box)
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}

import TypeError = require('opaque-kit')

function imported(value: unknown) {
  if (value) throw new TypeError()
}

export async function importedError(box: Parcel & { query: Pen }) {
  try { imported(box) } catch {}
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}
