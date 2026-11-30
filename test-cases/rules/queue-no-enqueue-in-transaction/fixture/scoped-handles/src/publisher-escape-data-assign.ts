import { beginTransaction } from '@sample/transactions'

type Row = { status: string }

function copyData(row: Row, patch: Row) {
  Object.assign(row, patch)
}

export async function updateData(row: Row) {
  const tx = await beginTransaction()
  const patch = { status: 'paid' }
  Object.assign(row, patch)
  copyData(row, patch)
  await tx.commit()
}
