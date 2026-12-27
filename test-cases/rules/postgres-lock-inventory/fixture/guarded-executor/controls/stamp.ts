import { write } from 'quill'
import type { Parcel, Pen } from 'quill/types'
import sql from 'sql-template-strings'
import { requireParcel as inspect, replaceParcel, keepParcel } from './guards'
import { unreadable } from 'opaque-kit'

function checkBox(item: unknown) {
  if (item === null || !item) { throw new Error('empty') }
}

function forwardBox(item: unknown) {
  if (item === null || !item) { throw new Error('empty') }
  inspect(item)
}

export async function stampWithinspect(box: Parcel & { query: Pen }) {
  inspect(box)
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}

export async function stampWithreplaceParcel(box: Parcel & { query: Pen }) {
  replaceParcel(box)
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}

export async function stampWithkeepParcel(box: Parcel & { query: Pen }) {
  keepParcel(box)
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}

export async function stampWithcheckBox(box: Parcel & { query: Pen }) {
  checkBox(box)
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}

export async function stampWithforwardBox(box: Parcel & { query: Pen }) {
  forwardBox(box)
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}

export async function stampWithunreadable(box: Parcel & { query: Pen }) {
  unreadable(box)
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}

export async function shadowed(box: Parcel & { query: Pen }, inspect: (arg: unknown) => void) {
  inspect(box)
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}

export async function mixed(box: Parcel & { query: Pen }) {
  inspect(box)
  keepParcel(box)
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}

const present = (item: unknown) => !!item
const leak = (item: unknown) => item

export async function checked(box: Parcel & { query: Pen }) {
  present(box)
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}

export async function returned(box: Parcel & { query: Pen }) {
  leak(box)
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}

import { localShadow } from './guards'

export async function parameterShadow(box: Parcel & { query: Pen }) {
  try { localShadow(box) } catch {}
  const ink = box.query ?? write
  await ink(sql`SELECT id FROM seals WHERE id = ${1} FOR UPDATE`)
}
