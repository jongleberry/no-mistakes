import { beginTransaction } from "@example/db";

export async function claim() {
  const tx = await beginTransaction();
  try {
    await tx.query("SELECT id FROM jobs WHERE id = 1 FOR UPDATE");
    await tx.commit();
  } catch (error) {
    await tx.rollback(error);
  } finally {
    tx.release();
  }
}
