import { beginTransaction, beginBoundedTransaction as bounded } from './db.mts'
import { imported } from './helper.mts'

async function local(handle?: Awaited<ReturnType<typeof beginTransaction>>) {
  if (handle) return handle('SELECT 1')
  await using inner = await bounded()
  await inner.commit()
}

export async function direct() {
  await using tx = await beginTransaction()
  await using second = await bounded()
  await second.commit()
  await tx.commit()
}

export async function helpers() {
  await using tx = await beginTransaction()
  await local(tx)
  await local()
  await imported()
  await tx.commit()
  await imported()
}

export async function redirected(options: object) {
  await using tx = await bounded(options)
  await using second = await beginTransaction()
}

export async function uncertain(options: object) {
  await using tx = await beginTransaction()
  await using second = await bounded(options)
}
