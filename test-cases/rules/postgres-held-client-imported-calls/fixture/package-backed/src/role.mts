import { beginTransaction as open } from './db.mts'
export async function getRole() {
  await using tx = await open()
  await tx.commit()
}
