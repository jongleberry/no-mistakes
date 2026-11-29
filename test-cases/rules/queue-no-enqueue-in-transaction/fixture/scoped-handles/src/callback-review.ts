import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'

export async function reportRows() {
  const tx = await beginTransaction()
  const publish = () => enqueue({ receiptId: 'mapped' })
  ;[1].forEach(publish)
  ;[1].forEach(() => tx.query('select 1'))
  tx.rows().map(enqueue)
  await tx.commit()
}

export async function mayBreak(skip: boolean) {
  receipt: {
    const tx = await beginTransaction()
    if (skip) break receipt
    await tx.commit()
  }
}

export async function mayContinue(ids: string[]) {
  for (const id of ids) {
    const tx = await beginTransaction()
    if (id.length === 0) continue
    await tx.rollback()
  }
}

export async function mayThrow(skip: boolean) {
  const tx = await beginTransaction()
  if (skip) throw Error('receipt skipped')
  await tx.rollback()
}
