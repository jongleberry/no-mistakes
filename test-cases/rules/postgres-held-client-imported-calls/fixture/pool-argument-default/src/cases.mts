import { beginTransaction as begin, beginBoundedTransaction as bounded, shared, other } from './db.mts'
import { omitted, useDefault, same, different, forwarded, dependent } from './helpers.mts'

export async function defaults(input: unknown) {
  await using tx = await begin()
  await bounded(5)
  await omitted()
  await bounded(5, undefined)
  await useDefault()
  await bounded(5, other)
  await different()
  await bounded(5, input)
  await forwarded(input)
  await tx.commit()
}

export async function explicitDefault() {
  await using tx = await begin(undefined)
  await bounded(5)
  await omitted()
  await tx.commit()
}

export async function unresolved(input: unknown) {
  await using tx = await begin(input)
  await bounded(5)
  await omitted()
  await tx.commit()
}

export async function resolved(input: unknown) {
  await using tx = await begin(shared)
  await bounded(5, shared)
  await same()
  await bounded(5, other)
  await different()
  await forwarded(shared)
  await forwarded(other)
  await bounded(5, input)
  await forwarded(input)
  await tx.commit()
}

export async function forwardedDefaults(args: unknown[]) {
  await using tx = await begin()
  await forwarded(undefined)
  await forwarded(...args)
  await tx.commit()
}

export async function dependentDefault() {
  await using tx = await begin(shared)
  await dependent(shared)
  await dependent(other)
  await dependent(shared, undefined)
}
