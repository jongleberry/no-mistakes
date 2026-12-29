import { write } from '@demo/database'
import * as catalog from './catalog.mts'
import { forwarded, throughAlias, throughOption } from './forward.mts'
import { details } from './queries.mts'

export async function direct() {
  const tail = await catalog.suffix()
  await write(details(tail)) // GAP
}

export async function nested() {
  const holder = await catalog.wrapped()
  const clause = holder.text
  await write(details(clause)) // GAP
}

export async function stored(ref) {
  const value = await catalog.changed(ref)
  await write(details(value)) // GAP
}

export async function indirect() {
  const value = await forwarded()
  await write(details(value)) // GAP
}

export async function option(ref) {
  const value = await throughOption(ref)
  await write(details(value)) // GAP
}

export async function fromList() {
  const values = await catalog.clauses()
  await write(details(values)) // GAP
}

export async function fromAlias() {
  const value = await throughAlias()
  await write(details(value)) // GAP
}
