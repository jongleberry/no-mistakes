import { beginTransaction } from "@example/db";
import { Repo } from "./repo";

export async function claim() {
  const tx = await beginTransaction();
  await tx.query("SELECT id FROM jobs WHERE id = 1 FOR UPDATE");
  await tx.execute("SELECT id FROM accounts WHERE id = 1 FOR UPDATE");
  await tx.commit();
}

export async function store() {
  const tx = await beginTransaction();
  const repo = new Repo(tx);
  await repo.save();
  await tx.commit();
}
