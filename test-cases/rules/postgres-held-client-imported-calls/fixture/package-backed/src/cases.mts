import { beginTransaction as open } from './db.mts'
import { beginTransaction } from './other.mts'

async function local() {
  await using inner = await open()
  await inner.commit()
}

export async function nested() {
  await using first = await open()
  await local()
  await first.commit()
}

async function join(tx: Awaited<ReturnType<typeof open>>) {
  await tx('SELECT 2')
}

export async function quiet() {
  await using first = await open()
  await join(first)
  await beginTransaction()
  await first.commit()
  await local()
  await using last = await open()
  await last.commit()
}

export async function redirected(readPool: unknown) {
  await using first = await open()
  await using second = await open({ client: readPool })
}

export async function uncertainHolder(options: object) {
  await using first = await open(options)
  await local()
}

type Handle = Awaited<ReturnType<typeof open>>

async function optional(handle?: Handle) {
  if (handle) return join(handle)
  await using own = await open()
  await own.commit()
}

async function wrapped(options: { handle?: Handle }) {
  if (options.handle) return join(options.handle)
  await using own = await open()
  await own.commit()
}

export async function joins(defaults: object) {
  await using outer = await open()
  await optional(outer)
  await wrapped({ handle: outer })
  const options = { handle: outer }
  await wrapped(options)
  await wrapped({ ...defaults, handle: outer })
  await outer.commit()
}
