import { beginTransaction, query } from "@example/db";
import { opaque } from "opaque";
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

export async function forwardClient() {
  const tx = await beginTransaction();
  await opaque(tx.client);
  await opaque({ client: tx.client });
  await opaque(tx.query);
  const { client } = tx;
  await opaque(client);
  await query(tx.client);
  await tx.commit();
}
