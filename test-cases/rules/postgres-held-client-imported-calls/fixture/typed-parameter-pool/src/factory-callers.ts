// The factory is configured by package name.
import { beginTx as byName } from "@fixture/tx";
import { beginTx } from "../packages/tx";
import { pool } from "./db";

export async function namedImport(url: string) {
  const tx = await byName(pool);
  await fetch(url);
  await tx.commit();
}

export async function relativeImport(url: string) {
  const tx = await beginTx(pool);
  await fetch(url);
  await tx.commit();
}
