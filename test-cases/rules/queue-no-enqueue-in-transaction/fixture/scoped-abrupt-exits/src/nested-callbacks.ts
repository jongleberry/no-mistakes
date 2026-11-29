import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'

export async function nestedSynchronous() {
  const tx = await beginTransaction()
  ;[1].forEach(() => {
    ;[2].forEach(() => tx.query('select 1'))
  })
  enqueue({ id: 'receipt' })
  await tx.commit()
}

export async function nestedDeferred() {
  const tx = await beginTransaction()
  ;[1].forEach(async () => {
    await Promise.resolve()
    ;[2].forEach(() => tx.query('select 1'))
  })
  await tx.commit()
}

export async function unawaitedMapper() {
  const tx = await beginTransaction()
  void Array.fromAsync([1], () => {
    tx.query('select 1')
    enqueue({ id: 'mapper' })
  })
  await tx.commit()
}
