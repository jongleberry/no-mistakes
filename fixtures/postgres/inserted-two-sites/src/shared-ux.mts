import { beginTransaction } from '@db/client'

const WHERE_ACTIVE = `
WHERE active = true
  AND archived_at IS NULL`

export async function sharedUx(on: boolean) {
  const tx = await beginTransaction({ isolationLevel: 'serializable' })
  // lock-reason: category: ux; prevents: repeated conflicts; writer: request retry
  await tx.query(`SELECT id FROM jobs ${on ? WHERE_ACTIVE : ''} FOR UPDATE`)
  await tx.commit()
}
