import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'

export async function contained(ids: string[]) {
  const tx = await beginTransaction()
  for (let i = 0; i < ids.length; i++) { break }
  for (const key in ids) { if (key) continue }
  for (const id of ids) { if (id) break }
  while (ids.length) { break }
  do { break } while (ids.length)
  inner: for (const id of ids) {
    if (id) continue inner
    break inner
  }
  switch (ids.length) {
    case 0: break
  }
  try {
    throw Error('handled within the scope')
  } catch {
    ids.length
  } finally {
    ids.length
  }
  async function later() { throw Error('different callable') }
  const deferred = async () => { throw Error('different callable') }
  enqueue({ ids })
  await tx.commit()
  await tx.rollback()
}

export async function mayContinueOuter(ids: string[]) {
  outer: for (const id of ids) {
    const tx = await beginTransaction()
    if (!id) continue outer
    await tx.commit()
  }
}

export async function mayBreakLoop(ids: string[]) {
  for (const id of ids) {
    const tx = await beginTransaction()
    if (!id) break
    await tx.commit()
  }
}

export async function mayThrowFromHandler(ids: string[]) {
  const tx = await beginTransaction()
  try {
    if (!ids.length) throw Error('missing receipts')
  } catch {
    if (!ids.length) throw Error('no receipts to save')
  } finally {
    if (ids.includes('invalid')) throw Error('invalid receipt')
  }
  await tx.commit()
}

export async function capturesWithSpread(ids: string[]) {
  const tx = await beginTransaction()
  ;[1].reduce(...ids, () => tx.query('select 1'))
  await tx.commit()
}
