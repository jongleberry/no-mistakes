import { beginTransaction } from './db.mts'
import { getRole } from './role.mts'

export async function imported() {
  await using tx = await beginTransaction()
  await getRole()
  await tx.commit()
}
