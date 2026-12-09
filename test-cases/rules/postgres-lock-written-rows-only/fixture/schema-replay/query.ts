import { beginTransaction } from "@example/db";

export async function record(id: number) {
  const tx = await beginTransaction();
  await tx.query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE", [id]);
  await tx.query("INSERT INTO account_events (id) VALUES ($1)", [id]);
}

export async function unnecessary(id: number) {
  const tx = await beginTransaction();
  await tx.query("SELECT id FROM subscriptions WHERE id = $1 FOR UPDATE", [id]);
  await tx.query("INSERT INTO account_events (id) VALUES ($1)", [id]);
}

export async function rewrite(id: number) {
  const tx = await beginTransaction();
  await tx.query("DELETE FROM ONLY accounts WHERE id IN (SELECT id FROM ONLY accounts WHERE id = $1 FOR UPDATE)", [id]);
}

export async function rebuild() {
  const tx = await beginTransaction();
  await tx.query("LOCK TABLE public.accounts IN SHARE MODE");
  await tx.query("ALTER TABLE public.account_events ADD COLUMN note text");
}

export async function rebuildWithoutSchemaEvidence() {
  const tx = await beginTransaction();
  await tx.query("LOCK TABLE accounts IN SHARE MODE");
  await tx.query("ALTER TABLE public.account_events ADD COLUMN note text");
}
